//! The task list under every program, and the other cores.
//! Eight programs, plus the hearth. Every core the machine reports is started.

use core::arch::asm;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use crate::mm::SparkRealm;

const SLOTS: usize = 8;
const CPUS: usize = 16;
const EMPTY: u8 = 0;
const RUNNABLE: u8 = 1;
const ON_CPU: u8 = 2;
const DEAD: u8 = 3;

#[derive(Clone, Copy)]
struct Slot {
    state: u8,
    nlen: u8,
    name: [u8; 64],
    realm: SparkRealm,
    word: u64,
}

static LOCK: AtomicBool = AtomicBool::new(false);
static ONLINE: AtomicU64 = AtomicU64::new(1);

static mut SLOTS_TAB: [Slot; SLOTS] = [Slot {
    state: EMPTY,
    nlen: 0,
    name: [0; 64],
    realm: SparkRealm {
        cr3: 0,
        spark: 0,
        va: 0,
        cup_top: 0,
        spark_len: 0,
        cup_base: 0,
        guard: 0,
        entry: 0,
    },
    word: 0,
}; SLOTS];

static mut AP_STACKS: [[u8; 8192]; 15] = [[0; 8192]; 15];

fn lock() {
    while LOCK.swap(true, Ordering::Acquire) {
        core::hint::spin_loop();
    }
}

fn unlock() {
    LOCK.store(false, Ordering::Release);
}

fn same(slot: &Slot, name: &[u8]) -> bool {
    slot.nlen as usize == name.len() && slot.name[..name.len()] == *name
}

/// Put a program on the list. `0` when it is queued. `-EAGAIN` when eight are open.
pub fn admit(name: &[u8], realm: SparkRealm) -> u64 {
    lock();
    let tab = unsafe { &mut *core::ptr::addr_of_mut!(SLOTS_TAB) };
    let mut slot = None;
    let mut i = 0usize;
    while i < SLOTS {
        // A finished program keeps its chair until `wait` collects the word.
        // Reusing it here threw that word away.
        if tab[i].state == EMPTY {
            slot = Some(i);
            break;
        }
        i += 1;
    }
    let Some(i) = slot else {
        unlock();
        return 0u64.wrapping_sub(11);
    };
    let n = name.len().min(64);
    tab[i].state = RUNNABLE;
    tab[i].nlen = n as u8;
    tab[i].name = [0; 64];
    let mut k = 0usize;
    while k < n {
        tab[i].name[k] = name[k];
        k += 1;
    }
    tab[i].realm = realm;
    tab[i].word = 0;
    unlock();
    0
}

/// Exit word of a program that already finished, and free its slot.
pub fn reap(name: &[u8]) -> Option<u64> {
    lock();
    let tab = unsafe { &mut *core::ptr::addr_of_mut!(SLOTS_TAB) };
    let mut i = 0usize;
    while i < SLOTS {
        if tab[i].state == DEAD && same(&tab[i], name) {
            let w = tab[i].word;
            tab[i].state = EMPTY;
            unlock();
            return Some(w);
        }
        i += 1;
    }
    unlock();
    None
}

/// Take a queued program by name and mark it on a core.
pub fn take_named(name: &[u8]) -> Option<SparkRealm> {
    lock();
    let tab = unsafe { &mut *core::ptr::addr_of_mut!(SLOTS_TAB) };
    let mut i = 0usize;
    while i < SLOTS {
        if tab[i].state == RUNNABLE && same(&tab[i], name) {
            tab[i].state = ON_CPU;
            let realm = tab[i].realm;
            unlock();
            return Some(realm);
        }
        i += 1;
    }
    unlock();
    None
}

/// A program another core is already running, or one still queued.
pub fn busy(name: &[u8]) -> bool {
    lock();
    let tab = unsafe { &*core::ptr::addr_of!(SLOTS_TAB) };
    let mut i = 0usize;
    while i < SLOTS {
        if (tab[i].state == RUNNABLE || tab[i].state == ON_CPU) && same(&tab[i], name) {
            unlock();
            return true;
        }
        i += 1;
    }
    unlock();
    false
}

/// The hearth is about to receive `word` itself. Free the chair in the same
/// breath, so a second `wait` cannot collect it too.
pub fn finish_delivered(realm_entry: u64, _word: u64) {
    lock();
    let tab = unsafe { &mut *core::ptr::addr_of_mut!(SLOTS_TAB) };
    let mut i = 0usize;
    while i < SLOTS {
        if tab[i].state == ON_CPU && tab[i].realm.entry == realm_entry {
            tab[i].state = EMPTY;
            tab[i].word = 0;
            break;
        }
        i += 1;
    }
    unlock();
}

pub struct Ready {
    pub nlen: usize,
    pub name: [u8; 64],
    pub realm: SparkRealm,
}

fn ready_of(slot: &Slot) -> Ready {
    Ready {
        nlen: slot.nlen as usize,
        name: slot.name,
        realm: slot.realm,
    }
}

/// Another queued program, if one is waiting. The name is the one it was spawned as.
pub fn take_other() -> Option<Ready> {
    lock();
    let tab = unsafe { &mut *core::ptr::addr_of_mut!(SLOTS_TAB) };
    let mut i = 0usize;
    while i < SLOTS {
        if tab[i].state == RUNNABLE {
            tab[i].state = ON_CPU;
            let ready = ready_of(&tab[i]);
            unlock();
            return Some(ready);
        }
        i += 1;
    }
    unlock();
    None
}

/// The program on this core finished.
pub fn finish(realm_entry: u64, word: u64) {
    lock();
    let tab = unsafe { &mut *core::ptr::addr_of_mut!(SLOTS_TAB) };
    let mut i = 0usize;
    while i < SLOTS {
        if tab[i].state == ON_CPU && tab[i].realm.entry == realm_entry {
            tab[i].state = DEAD;
            tab[i].word = word;
            break;
        }
        i += 1;
    }
    unlock();
}

pub fn online() -> u64 {
    ONLINE.load(Ordering::Acquire)
}

/// Which core is executing. The task register survives a spark: each core
/// loaded its own TSS, and a spark cannot change that. The GS base does not
/// survive `enter_user_in`, so it is not the id.
fn this_index() -> u64 {
    let sel: u16;
    unsafe {
        asm!("str ax", out("ax") sel, options(nomem, nostack, preserves_flags));
    }
    let sel = (sel as u64) & 0xFFF8;
    // Boot core TSS is 0x28. Other cores start at GDT slot 7 (selector 0x38).
    if sel < 0x38 {
        return 0;
    }
    let gdt_i = sel / 8;
    gdt_i.saturating_sub(7) / 2 + 1
}

pub fn cpu_index() -> usize {
    let i = this_index() as usize;
    if i < CPUS { i } else { 0 }
}

pub fn bsp() -> bool {
    this_index() == 0
}

/// Application cores park here and pull programs.
pub extern "sysv64" fn ap_main(id: u64) -> ! {
    let index = id as usize;
    if index > 0 && index < CPUS {
        let sel = crate::gdt::adopt_cpu(index - 1, ap_stack_top(index));
        let (limit, base) = crate::gdt::gdt_ptr();
        lidt_ltr(sel, base, limit);
    }
    ONLINE.fetch_add(1, Ordering::Release);
    ap_continue()
}

fn ap_stack_top(index: usize) -> u64 {
    unsafe {
        let base = core::ptr::addr_of!(AP_STACKS[index - 1]) as u64;
        base + 8192
    }
}

fn lidt_ltr(sel: u16, gdt_base: u64, gdt_limit: u16) {
    #[repr(C, packed)]
    struct Ptr {
        limit: u16,
        base: u64,
    }
    unsafe {
        let g = Ptr {
            limit: gdt_limit,
            base: gdt_base,
        };
        asm!("lgdt [{}]", in(reg) &g, options(readonly, nostack, preserves_flags));
        asm!("ltr ax", in("ax") sel, options(nostack, preserves_flags));
        crate::idt::load();
    }
}

pub fn ap_continue() -> ! {
    loop {
        if let Some(ready) = take_other() {
            let n = ready.nlen.min(64);
            crate::house::bind_spark(&ready.name[..n], &ready.realm);
            crate::house::enter_user_in(ready.realm.entry, ready.realm.cup_top, ready.realm.cr3);
        }
        unsafe { asm!("hlt", options(nomem, nostack, preserves_flags)) };
    }
}

/// Start every other core. One core is a normal boot. QEMU's fw_cfg and an
/// ACPI MADT are both accepted. A core that does not answer is left down.
pub fn boot_cpus() {
    let (count, ids) = cpu_ids();
    if count <= 1 {
        return;
    }
    let tramp = include_bytes!("../ap.bin");
    let dest = 0x7000u64;
    let mut i = 0usize;
    while i < tramp.len() {
        unsafe { ((dest + i as u64) as *mut u8).write_volatile(tramp[i]) };
        i += 1;
    }
    let magic = dest + 150;
    let pml4 = magic + 8;
    let stack = magic + 16;
    let cpuid = magic + 24;
    let entry = magic + 32;
    write_u64(pml4, crate::mm::kernel_cr3());
    write_u64(entry, ap_main as *const () as u64);
    let bsp = bsp_apic_id();
    let mut n = 0usize;
    let mut ap = 1usize;
    while n < count && ap < CPUS {
        let id = ids[n];
        if id != bsp {
            write_u64(stack, ap_stack_top(ap));
            write_u64(cpuid, ap as u64);
            sipi(id);
            ap += 1;
        }
        n += 1;
    }
    let mut spins = 0u32;
    while ONLINE.load(Ordering::Acquire) < count as u64 && spins < 50_000_000 {
        core::hint::spin_loop();
        spins += 1;
    }
    let up = online();
    if up > 1 {
        crate::start::serial_print("kindling: cores ");
        crate::start::serial_u64(up);
        crate::start::serial_print("\n");
    }
}

fn cpu_ids() -> (usize, [u32; CPUS]) {
    let mut ids = [0u32; CPUS];
    let mut n = 0usize;
    if let Some((count, found)) = madt_ids() {
        while n < count && n < CPUS {
            ids[n] = found[n];
            n += 1;
        }
    }
    if n == 0 {
        let count = fw_nb_cpus() as usize;
        let count = if count == 0 { 1 } else { count.min(CPUS) };
        while n < count {
            ids[n] = n as u32;
            n += 1;
        }
    }
    if n == 0 {
        ids[0] = bsp_apic_id();
        n = 1;
    }
    (n, ids)
}

fn fw_nb_cpus() -> u16 {
    unsafe {
        outw(0x510, 0);
        let mut sig = [0u8; 4];
        let mut i = 0usize;
        while i < 4 {
            sig[i] = inb(0x511);
            i += 1;
        }
        if &sig != b"QEMU" {
            return 1;
        }
        outw(0x510, 0x05);
        let lo = inb(0x511) as u16;
        let hi = inb(0x511) as u16;
        let n = lo | (hi << 8);
        if n == 0 { 1 } else { n }
    }
}

fn madt_ids() -> Option<(usize, [u32; CPUS])> {
    let rsdp = find_rsdp()?;
    let rev = unsafe { (rsdp as *const u8).add(15).read_volatile() };
    let root = if rev >= 2 {
        unsafe { (rsdp as *const u8).add(24).cast::<u64>().read_unaligned() }
    } else {
        unsafe { (rsdp as *const u8).add(16).cast::<u32>().read_unaligned() as u64 }
    };
    if root == 0 {
        return None;
    }
    let sig = unsafe { core::slice::from_raw_parts(root as *const u8, 4) };
    let entries_are_64 = sig == b"XSDT";
    if sig != b"RSDT" && !entries_are_64 {
        return None;
    }
    let len = unsafe { (root as *const u8).add(4).cast::<u32>().read_unaligned() } as u64;
    if len < 36 || len > 4096 {
        return None;
    }
    let mut off = 36u64;
    let step = if entries_are_64 { 8 } else { 4 };
    while off + step <= len {
        let ptr = if entries_are_64 {
            unsafe { (root as *const u8).add(off as usize).cast::<u64>().read_unaligned() }
        } else {
            unsafe { (root as *const u8).add(off as usize).cast::<u32>().read_unaligned() as u64 }
        };
        off += step;
        if ptr == 0 {
            continue;
        }
        let s = unsafe { core::slice::from_raw_parts(ptr as *const u8, 4) };
        if s == b"APIC" {
            return Some(parse_madt(ptr));
        }
    }
    None
}

fn parse_madt(ptr: u64) -> (usize, [u32; CPUS]) {
    let mut ids = [0u32; CPUS];
    let mut n = 0usize;
    let len = unsafe { (ptr as *const u8).add(4).cast::<u32>().read_unaligned() } as u64;
    let mut off = 44u64;
    while off + 2 <= len && n < CPUS {
        let typ = unsafe { (ptr as *const u8).add(off as usize).read_volatile() };
        let rec = unsafe { (ptr as *const u8).add(off as usize + 1).read_volatile() } as u64;
        if rec < 2 {
            break;
        }
        if typ == 0 && rec >= 8 && off + rec <= len {
            let flags = unsafe { (ptr as *const u8).add(off as usize + 4).cast::<u32>().read_unaligned() };
            if flags & 1 != 0 {
                let id = unsafe { (ptr as *const u8).add(off as usize + 3).read_volatile() };
                ids[n] = id as u32;
                n += 1;
            }
        }
        off += rec;
    }
    if n == 0 {
        ids[0] = bsp_apic_id();
        n = 1;
    }
    (n, ids)
}

fn find_rsdp() -> Option<u64> {
    let mut p = 0xE0000u64;
    while p < 0x100000 {
        let sig = unsafe { core::slice::from_raw_parts(p as *const u8, 8) };
        if sig == b"RSD PTR " {
            return Some(p);
        }
        p += 16;
    }
    None
}

fn bsp_apic_id() -> u32 {
    unsafe { (0xFEE0_0020u64 as *const u32).read_volatile() >> 24 }
}

fn sipi(apic_id: u32) {
    icr(apic_id, 0x0000_4500);
    spin();
    icr(apic_id, 0x0000_4600 | 7);
    spin();
    icr(apic_id, 0x0000_4600 | 7);
    spin();
}

fn icr(apic_id: u32, low: u32) {
    unsafe {
        let base = 0xFEE0_0000u64;
        icr_wait();
        (base as *mut u32).byte_add(0x310).write_volatile(apic_id << 24);
        (base as *mut u32).byte_add(0x300).write_volatile(low);
        icr_wait();
    }
}

fn icr_wait() {
    let mut n = 0u32;
    while unsafe { (0xFEE0_0300u64 as *const u32).read_volatile() } & (1 << 12) != 0 && n < 100_000
    {
        core::hint::spin_loop();
        n += 1;
    }
}

fn spin() {
    let mut n = 0u32;
    while n < 1_000_000 {
        core::hint::spin_loop();
        n += 1;
    }
}

fn write_u64(at: u64, v: u64) {
    let b = v.to_le_bytes();
    let mut i = 0usize;
    while i < 8 {
        unsafe { ((at + i as u64) as *mut u8).write_volatile(b[i]) };
        i += 1;
    }
}

unsafe fn outw(port: u16, val: u16) {
    unsafe {
        asm!("out dx, ax", in("dx") port, in("ax") val, options(nomem, nostack, preserves_flags))
    }
}

unsafe fn inb(port: u16) -> u8 {
    let v: u8;
    unsafe {
        asm!("in al, dx", out("al") v, in("dx") port, options(nomem, nostack, preserves_flags));
    }
    v
}
