//! House calls — Gleam's own gate (`int 0xE0`). Not Linux.
//! Numbers survive the future `syscall/sysret` upgrade.

use core::arch::asm;
use core::ptr::{addr_of, addr_of_mut};
use core::sync::atomic::{AtomicBool, Ordering};

use crate::mm::SparkRealm;
#[cfg(feature = "house-test")]
use crate::start::serial_u64;
use crate::start::{hcf, serial_print};

pub const YIELD: u64 = 0;
pub const EXIT: u64 = 1;
pub const WRITE: u64 = 2;
pub const SLEEP: u64 = 3;
pub const TIME: u64 = 4;
pub const SPAWN: u64 = 5;
pub const GRANT: u64 = 6;
pub const FLUSH: u64 = 7;
pub const READ: u64 = 10;
pub const ROLL: u64 = crate::book::ROLL;
pub const ENLIST: u64 = crate::book::ENLIST;
pub const CHOOSE: u64 = crate::book::CHOOSE;
pub const DISMISS: u64 = crate::book::DISMISS;
pub const CAST: u64 = 15;

const EPERM: u64 = 1;
const EFAULT: u64 = 14;
const EIO: u64 = 5;
const EAGAIN: u64 = 11;
const ENOSYS: u64 = 38;

fn err(n: u64) -> u64 {
    0u64.wrapping_sub(n)
}

/// No Light: the sitting ends. Serial and glass, so iron sees the halt.
fn speak_exit(code: u64) {
    let mut buf = [0u8; 48];
    let p = b"kindling: gleam exit ";
    let mut n = 0usize;
    while n < p.len() {
        buf[n] = p[n];
        n += 1;
    }
    if code == 0 {
        buf[n] = b'0';
        n += 1;
    } else {
        let mut tmp = [0u8; 20];
        let mut i = 20usize;
        let mut x = code;
        while x > 0 {
            i -= 1;
            tmp[i] = b'0' + (x % 10) as u8;
            x /= 10;
        }
        while i < 20 {
            buf[n] = tmp[i];
            n += 1;
            i += 1;
        }
    }
    buf[n] = b'\n';
    n += 1;
    let s = core::str::from_utf8(&buf[..n]).unwrap();
    serial_print(s);
    crate::glass::put_bytes(buf.as_ptr(), n as u64);
}

#[inline]
unsafe fn outb(port: u16, val: u8) {
    unsafe {
        asm!("out dx, al", in("dx") port, in("al") val, options(nomem, nostack, preserves_flags));
    }
}

#[inline]
unsafe fn inb(port: u16) -> u8 {
    let v: u8;
    unsafe {
        asm!("in al, dx", out("al") v, in("dx") port, options(nomem, nostack, preserves_flags));
    }
    v
}

fn wait_8042() {
    let mut n = 0u32;
    while n < 100_000 {
        if unsafe { inb(0x64) } & 2 == 0 {
            return;
        }
        n = n.saturating_add(1);
        core::hint::spin_loop();
    }
}

fn pause_cast() {
    let mut n = 0u32;
    while n < 200_000 {
        n = n.saturating_add(1);
        core::hint::spin_loop();
    }
}

#[repr(C, packed)]
struct IdtPtr {
    limit: u16,
    base: u64,
}

static EMPTY_IDT: IdtPtr = IdtPtr { limit: 0, base: 0 };

/// Recast the fire. 8042 pulse, CF9, then a triple fault. Never returns.
fn recast() -> ! {
    let p = b"the fire is recast\n";
    serial_print("the fire is recast\n");
    crate::glass::put_bytes(p.as_ptr(), p.len() as u64);
    wait_8042();
    unsafe {
        outb(0x64, 0xFE);
    }
    pause_cast();
    unsafe {
        outb(0xCF9, 0x02);
        outb(0xCF9, 0x06);
        outb(0xCF9, 0x0E);
    }
    pause_cast();
    unsafe {
        asm!("lidt [{}]", in(reg) core::ptr::addr_of!(EMPTY_IDT));
        asm!("ud2", options(noreturn));
    }
}

fn write_serial(buf: *const u8, len: u64) -> u64 {
    if buf.is_null() || len > (1 << 20) {
        return err(EPERM);
    }
    let mut done = 0u64;
    let mut i = 0u64;
    while i < len {
        let b = unsafe { buf.add(i as usize).read_volatile() };
        // Serial honors `\n` -> `\r\n` via the shared putter path.
        crate::start::serial_put_byte(b);
        done += 1;
        i += 1;
    }
    done
}

fn covers(ptr: u64, len: u64, base: u64, size: u64) -> bool {
    if len == 0 {
        return true;
    }
    let Some(end) = ptr.checked_add(len) else {
        return false;
    };
    let Some(bend) = base.checked_add(size) else {
        return false;
    };
    ptr >= base && end <= bend
}

/// A spark may only hand Kindling its own image or its cup.
/// The first spark and a spawned one share this check.
fn user_ok(ptr: u64, len: u64) -> bool {
    let b = cur_bounds();
    if b.on == 0 {
        return false;
    }
    let span = b.len.div_ceil(crate::mm::PAGE) * crate::mm::PAGE;
    covers(ptr, len, b.va, span) || covers(ptr, len, b.cup, b.cup_len)
}

const NAME_CAP: usize = 64;
const ID_CPUS: usize = 16;

#[derive(Clone, Copy)]
struct Bounds {
    on: u64,
    va: u64,
    len: u64,
    cup: u64,
    cup_len: u64,
}

#[derive(Clone, Copy)]
struct Ident {
    name: [u8; NAME_CAP],
    nlen: usize,
    parent: [u8; NAME_CAP],
    parent_nlen: usize,
    cur: Bounds,
    par: Bounds,
    realm: SparkRealm,
    live: u8,
}

const fn empty_bounds() -> Bounds {
    Bounds {
        on: 0,
        va: 0,
        len: 0,
        cup: 0,
        cup_len: 0,
    }
}

const fn empty_ident() -> Ident {
    Ident {
        name: [0; NAME_CAP],
        nlen: 0,
        parent: [0; NAME_CAP],
        parent_nlen: 0,
        cur: empty_bounds(),
        par: empty_bounds(),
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
        live: 0,
    }
}

static mut IDENTS: [Ident; ID_CPUS] = [empty_ident(); ID_CPUS];

fn ident() -> *mut Ident {
    unsafe { addr_of_mut!(IDENTS).cast::<Ident>().add(crate::sched::cpu_index()) }
}

fn cur_bounds() -> Bounds {
    unsafe { (*ident()).cur }
}

fn bounds_of(va: u64, len: u64, cup: u64, cup_len: u64) -> Bounds {
    Bounds {
        on: 1,
        va,
        len,
        cup,
        cup_len,
    }
}

/// Suite commands. ASCII case is folded. Readable, never writable.
const GROVE: &[&[u8]] = &[
    b"grove",
    b"bulwark",
    b"seal",
    b"seal-login",
    b"seald",
    b"pixie",
    b"siren",
    b"goblin",
    b"knock",
    b"mourama",
    b"kur",
    b"magpie",
    b"fairy",
    b"fairy-lantern",
    b"spellbook",
    b"hearth",
    b"rift",
    b"scroll",
];

fn write_name(slot: *mut [u8; NAME_CAP], name: &[u8]) -> usize {
    let n = name.len().min(NAME_CAP);
    unsafe {
        let p = slot as *mut u8;
        let mut i = 0usize;
        while i < n {
            p.add(i).write(name[i]);
            i += 1;
        }
        while i < NAME_CAP {
            p.add(i).write(0);
            i += 1;
        }
    }
    n
}

/// The first spark on this core. Clears any saved parent. `va` is the address the spark uses.
pub fn note_image(name: &[u8], va: u64, len: u64, cup: u64, cup_len: u64) {
    unsafe {
        let id = ident();
        let n = write_name(addr_of_mut!((*id).name), name);
        (*id).nlen = n;
        (*id).parent_nlen = 0;
        (*id).par = empty_bounds();
        (*id).cur = bounds_of(va, len, cup, cup_len);
        (*id).live = 1;
    }
}

/// This core is about to run `realm`. The name and the memory check belong to it alone.
pub fn bind_spark(name: &[u8], realm: &SparkRealm) {
    note_image(
        name,
        realm.va,
        realm.spark_len,
        realm.cup_base,
        crate::mm::STACK_MANA,
    );
    unsafe {
        let id = ident();
        (*id).realm = *realm;
        (*id).live = 1;
    }
}

fn bound_live() -> bool {
    unsafe { (*ident()).live != 0 }
}

fn bound_realm() -> SparkRealm {
    unsafe { (*ident()).realm }
}

fn clear_bound() {
    unsafe { (*ident()).live = 0 }
}

/// A core that is not the hearth finished its spark. The hearth's chair stays put.
fn ap_finished(word: u64) -> ! {
    house_leave_lock();
    if bound_live() {
        let realm = bound_realm();
        crate::sched::finish(realm.entry, word);
        crate::mm::drop_spark(&realm);
        clear_bound();
    }
    crate::sched::ap_continue();
}

/// A spawned spark on this core. The current name and bounds come back when it smoors.
pub fn note_child_image(name: &[u8], va: u64, len: u64, cup: u64, cup_len: u64) {
    unsafe {
        let id = ident();
        let parent = (*id).name;
        let pn = (*id).nlen;
        (*id).parent = parent;
        (*id).parent_nlen = pn;
        let n = write_name(addr_of_mut!((*id).name), name);
        (*id).nlen = n;
        (*id).par = (*id).cur;
        (*id).cur = bounds_of(va, len, cup, cup_len);
        (*id).live = 1;
    }
}

fn restore_parent() {
    unsafe {
        let id = ident();
        (*id).name = (*id).parent;
        (*id).nlen = (*id).parent_nlen;
        (*id).parent_nlen = 0;
        (*id).cur = (*id).par;
        (*id).par = empty_bounds();
    }
}

fn swap_identity() {
    unsafe {
        let id = ident();
        let name = (*id).name;
        let nlen = (*id).nlen;
        let parent = (*id).parent;
        let pn = (*id).parent_nlen;
        (*id).name = parent;
        (*id).nlen = pn;
        (*id).parent = name;
        (*id).parent_nlen = nlen;
        let cur = (*id).cur;
        let par = (*id).par;
        (*id).cur = par;
        (*id).par = cur;
    }
}

fn spark_name() -> [u8; NAME_CAP] {
    unsafe { (*ident()).name }
}

fn spark_nlen() -> usize {
    unsafe { (*ident()).nlen }
}

fn user_name(ptr: u64) -> ([u8; NAME_CAP], usize) {
    let mut name = [0u8; NAME_CAP];
    let mut n = 0usize;
    while n < NAME_CAP {
        let b = unsafe { ((ptr + n as u64) as *const u8).read_volatile() };
        if b == 0 {
            break;
        }
        name[n] = b;
        n += 1;
    }
    (name, n)
}

fn eq_fold(name: &[u8], grove: &[u8]) -> bool {
    if name.len() != grove.len() {
        return false;
    }
    let mut i = 0usize;
    while i < name.len() {
        let b = name[i];
        let f = if b.is_ascii_uppercase() { b + 32 } else { b };
        if f != grove[i] {
            return false;
        }
        i += 1;
    }
    true
}

fn grove_name(name: &[u8]) -> bool {
    let mut i = 0usize;
    while i < GROVE.len() {
        if eq_fold(name, GROVE[i]) {
            return true;
        }
        i += 1;
    }
    false
}

/// Programs that are not Grove. Exact case, so `LEAF` stays a hand leaf.
const KINDLED: &[&[u8]] = &[
    b"ingle",
    b"keeper",
    b"bud",
    b"leaf",
    b"tale",
    b"wick",
    b"ember",
    b"gleam",
    b"pane",
    b"splanc",
];

enum Place {
    Grove,
    Hand,
    Kindled,
}

fn kindled_name(name: &[u8]) -> bool {
    let mut i = 0usize;
    while i < KINDLED.len() {
        if KINDLED[i] == name {
            return true;
        }
        i += 1;
    }
    crate::cairn::is_kindled(name)
}

fn place(name: &[u8]) -> Place {
    if grove_name(name) {
        Place::Grove
    } else if kindled_name(name) {
        Place::Kindled
    } else {
        Place::Hand
    }
}

/// A hand leaf is not a program. Grove and kindled names may be kindled.
pub fn may_spawn(name: &[u8]) -> bool {
    !matches!(place(name), Place::Hand)
}

/// Leaves the house spark already uses. A name with no row was handed nothing.
/// The spark's own name does not hand it anything else.
fn handed(name: &[u8]) -> bool {
    let spark = spark_name();
    let n = spark_nlen();
    let who = &spark[..n];
    let allow: &[&[u8]] = match who {
        b"ingle" | b"keeper" => &[b"hand"],
        b"bud" => &[b"page"],
        b"leaf" => &[b"LEAF"],
        b"tale" => &[b"first-leaf", b"slate"],
        b"wick" => &[b"second-leaf"],
        _ => &[],
    };
    let mut i = 0usize;
    while i < allow.len() {
        if allow[i] == name {
            return true;
        }
        i += 1;
    }
    false
}

/// Book names stay refused. Three places otherwise.
/// Grove may be read, never written. A kindled program is not a leaf.
/// A hand leaf is only the one this spark was handed.
fn user_leaf_ok(n: u64, name: u64) -> bool {
    if n != crate::cairn::GLEAN && n != crate::cairn::STOW {
        return true;
    }
    let (buf, nl) = user_name(name);
    let nm = &buf[..nl];
    let seal = nm == b"hands" || nm == b"twin";
    if n == crate::cairn::GLEAN && seal {
        return false;
    }
    if n == crate::cairn::STOW && (seal || nm == b"hand") {
        return false;
    }
    match place(nm) {
        Place::Grove => n == crate::cairn::GLEAN,
        Place::Kindled => false,
        Place::Hand => handed(nm),
    }
}

fn user_args_ok(n: u64, a0: u64, a1: u64, a2: u64) -> u64 {
    let ok = match n {
        WRITE => a0 != 1 && a0 != 2 || user_ok(a1, a2),
        READ => a0 != 0 || user_ok(a1, a2),
        FLUSH => a1 == 0 || user_ok(a0, a1),
        crate::cairn::GLEAN | crate::cairn::STOW => {
            user_ok(a0, 65) && user_ok(a1, a2) && user_leaf_ok(n, a0)
        }
        SPAWN | 17 => user_ok(a0, 65),
        ROLL => user_ok(a0, a1),
        ENLIST => user_ok(a0, 32) && user_ok(a1, 64) && user_ok(a2, 64),
        CHOOSE | DISMISS => user_ok(a0, 32) && user_ok(a1, 64),
        crate::book::UNLOCK => user_ok(a0, 64),
        _ => true,
    };
    if ok {
        0
    } else if matches!(n, crate::cairn::GLEAN | crate::cairn::STOW)
        && user_ok(a0, 65)
        && user_ok(a1, a2)
        && !user_leaf_ok(n, a0)
    {
        err(EPERM)
    } else {
        err(EFAULT)
    }
}

/// Kernel dispatcher. Pure + testable: no asm here, `int 0xE0` stub calls
/// [`house_entry`] which forwards here.
pub fn dispatch(n: u64, a0: u64, a1: u64, a2: u64) -> u64 {
    match n {
        YIELD => {
            // Another core keeps the spark it was given. Stealing here used to
            // name that spark "task" and sit in the hearth's only spare chair.
            if !crate::sched::bsp() {
                return 0;
            }
            if !parent_running() {
                if let Some(ready) = crate::sched::take_other() {
                    let n = ready.nlen.min(NAME_CAP);
                    crate::house::note_child_image(
                        &ready.name[..n],
                        ready.realm.va,
                        ready.realm.spark_len,
                        ready.realm.cup_base,
                        crate::mm::STACK_MANA,
                    );
                    kindle(ready.realm);
                    return 0;
                }
            }
            if child_running() || parent_running() {
                unsafe { addr_of_mut!(SWITCH).write_volatile(SWITCH_YIELD) };
            }
            0
        }
        EXIT => {
            if !crate::sched::bsp() {
                ap_finished(a0);
            }
            if parent_running() {
                if parked_child() {
                    unsafe { addr_of_mut!(PARENT_GONE).write_volatile(1) };
                    unsafe { addr_of_mut!(SWITCH).write_volatile(SWITCH_TO_CHILD) };
                } else {
                    speak_exit(a0);
                    hcf();
                }
                0
            } else if light_live() {
                let realm = take_child();
                crate::sched::finish_delivered(realm.entry, a0);
                crate::mm::drop_spark(&realm);
                clear_park();
                if !crate::sched::bsp() {
                    crate::sched::ap_continue();
                }
                if parent_gone() {
                    speak_exit(a0);
                    hcf();
                }
                smoor(a0);
                0
            } else {
                speak_exit(a0);
                hcf();
            }
        }
        WRITE => {
            if a0 == 1 || a0 == 2 {
                let n = write_serial(a1 as *const u8, a2);
                if (n as i64) >= 0 {
                    crate::glass::put_bytes(a1 as *const u8, a2);
                }
                n
            } else {
                err(EPERM)
            }
        }
        READ => {
            if a0 == 0 {
                crate::kbd::read(a1 as *mut u8, a2)
            } else {
                err(EPERM)
            }
        }
        SLEEP => {
            crate::timer::sleep_ms(a0);
            0
        }
        TIME => crate::timer::ms(),
        crate::cairn::GLEAN => crate::cairn::glean(a0, a1, a2),
        crate::cairn::STOW => crate::cairn::stow(a0, a1, a2),
        SPAWN => crate::cairn::spawn(a0),
        17 => crate::cairn::wait(a0),
        ROLL => crate::book::roll(a0, a1),
        ENLIST => crate::book::enlist(a0, a1, a2),
        CHOOSE => crate::book::choose(a0, a1),
        DISMISS => crate::book::dismiss(a0, a1),
        crate::book::UNLOCK => crate::book::unlock(a0),
        CAST => recast(),
        GRANT => err(EAGAIN),
        FLUSH => crate::glass::flush(a0, a1),
        _ => err(ENOSYS),
    }
}

/// C entry for the asm stub: `(n, a0, a1, a2) -> ret`.
/// Asm stub shuffles into SysV (`rdi,rsi,rdx,rcx`). The UEFI target's
/// `extern "C"` is win64, so this is pinned.
static HOUSE_LOCK: AtomicBool = AtomicBool::new(false);
static mut HOUSE_HELD: [u8; 16] = [0; 16];

fn house_enter_lock() {
    while HOUSE_LOCK.swap(true, Ordering::Acquire) {
        core::hint::spin_loop();
    }
    unsafe { HOUSE_HELD[crate::sched::cpu_index()] = 1 }
}

fn house_leave_lock() {
    let i = crate::sched::cpu_index();
    unsafe {
        if HOUSE_HELD[i] == 0 {
            return;
        }
        HOUSE_HELD[i] = 0;
    }
    HOUSE_LOCK.store(false, Ordering::Release);
}

/// `wait` parks without holding the house lock, so the core that is running
/// the program can still exit and write its last word.
pub fn breathe() {
    house_leave_lock();
    let mut i = 0u32;
    while i < 4096 {
        core::hint::spin_loop();
        i += 1;
    }
    house_enter_lock();
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn house_entry(n: u64, a0: u64, a1: u64, a2: u64, cs: u64) -> u64 {
    let ring3 = (cs & 3) == 3;
    if ring3 {
        house_enter_lock();
    }
    let ret = if ring3 {
        if cur_bounds().on != 0 {
            let bad = user_args_ok(n, a0, a1, a2);
            if bad != 0 {
                house_leave_lock();
                return bad;
            }
        } else if n == crate::cairn::GLEAN || n == crate::cairn::STOW {
            house_leave_lock();
            return err(EFAULT);
        }
        dispatch(n, a0, a1, a2)
    } else {
        dispatch(n, a0, a1, a2)
    };
    if ring3 {
        house_leave_lock();
    }
    ret
}

/// After `house_entry`: kindle a waiting spark, smoor into the Light, or
/// hand `ret` back so `vec_house` can iretq. `frame` is rsp at the 19-qword
/// house frame (see `idt.rs`).
#[unsafe(no_mangle)]
pub extern "sysv64" fn house_after(frame: u64, ret: u64) -> u64 {
    let sw = unsafe { addr_of!(SWITCH).read_volatile() };
    match sw {
        SWITCH_KINDLE => {
            save_light(frame);
            unsafe { addr_of_mut!(SWITCH).write_volatile(0) };
            house_kindle_enter();
        }
        SWITCH_SMOOR => {
            unsafe { addr_of_mut!(SWITCH).write_volatile(0) };
            resume(addr_of!(LIGHT) as u64);
        }
        SWITCH_YIELD => {
            unsafe { addr_of_mut!(SWITCH).write_volatile(0) };
            if parent_running() {
                save_light(frame);
                switch_to_child();
            } else {
                park_child(frame);
                switch_to_parent();
            }
        }
        SWITCH_TO_CHILD => {
            unsafe { addr_of_mut!(SWITCH).write_volatile(0) };
            switch_to_child();
        }
        _ => ret,
    }
}

// --- Two sparks. The parent stays parked inside spawn. yield switches.
// A spark that never yields still runs to the end, and spawn returns its word.

const SWITCH_KINDLE: u64 = 1;
const SWITCH_SMOOR: u64 = 2;
const SWITCH_YIELD: u64 = 3;
const SWITCH_TO_CHILD: u64 = 4;

// House frame slots (qword), matching vec_house after `call house_entry`.
const FR_R11: usize = 0;
const FR_R10: usize = 1;
const FR_R9: usize = 2;
const FR_R8: usize = 3;
const FR_RCX: usize = 4;
const FR_RDX: usize = 5;
const FR_RSI: usize = 6;
const FR_RDI: usize = 7;
const FR_R15: usize = 8;
const FR_R14: usize = 9;
const FR_R13: usize = 10;
const FR_R12: usize = 11;
const FR_RBP: usize = 12;
const FR_RBX: usize = 13;
const FR_RIP: usize = 14;
const FR_CS: usize = 15;
const FR_RFLAGS: usize = 16;
const FR_RSP: usize = 17;
const FR_SS: usize = 18;

#[repr(C)]
struct Light {
    live: u64,
    word: u64,
    cr3: u64,
    rbx: u64,
    rbp: u64,
    r12: u64,
    r13: u64,
    r14: u64,
    r15: u64,
    r11: u64,
    r10: u64,
    r9: u64,
    r8: u64,
    rcx: u64,
    rdx: u64,
    rsi: u64,
    rdi: u64,
    rip: u64,
    cs: u64,
    rflags: u64,
    rsp: u64,
    ss: u64,
    child: SparkRealm,
}

static mut LIGHT: Light = Light {
    live: 0,
    word: 0,
    cr3: 0,
    rbx: 0,
    rbp: 0,
    r12: 0,
    r13: 0,
    r14: 0,
    r15: 0,
    r11: 0,
    r10: 0,
    r9: 0,
    r8: 0,
    rcx: 0,
    rdx: 0,
    rsi: 0,
    rdi: 0,
    rip: 0,
    cs: 0,
    rflags: 0,
    rsp: 0,
    ss: 0,
    child: SparkRealm {
        cr3: 0,
        spark: 0,
        va: 0,
        cup_top: 0,
        spark_len: 0,
        cup_base: 0,
        guard: 0,
        entry: 0,
    },
};

static mut SWITCH: u64 = 0;
static mut PARK: Light = Light {
    live: 0,
    word: 0,
    cr3: 0,
    rbx: 0,
    rbp: 0,
    r12: 0,
    r13: 0,
    r14: 0,
    r15: 0,
    r11: 0,
    r10: 0,
    r9: 0,
    r8: 0,
    rcx: 0,
    rdx: 0,
    rsi: 0,
    rdi: 0,
    rip: 0,
    cs: 0,
    rflags: 0,
    rsp: 0,
    ss: 0,
    child: SparkRealm {
        cr3: 0,
        spark: 0,
        va: 0,
        cup_top: 0,
        spark_len: 0,
        cup_base: 0,
        guard: 0,
        entry: 0,
    },
};
static mut IN_PARENT: u64 = 0;
static mut PARENT_GONE: u64 = 0;

fn parent_running() -> bool {
    unsafe { addr_of!(IN_PARENT).read_volatile() != 0 }
}

fn parent_gone() -> bool {
    unsafe { addr_of!(PARENT_GONE).read_volatile() != 0 }
}

fn parked_child() -> bool {
    unsafe { addr_of!(PARK).read_volatile().live != 0 }
}

fn child_running() -> bool {
    light_live() && !parent_running()
}

fn clear_park() {
    unsafe { addr_of_mut!(PARK).write_volatile(Light {
        live: 0,
        word: 0,
        cr3: 0,
        rbx: 0,
        rbp: 0,
        r12: 0,
        r13: 0,
        r14: 0,
        r15: 0,
        r11: 0,
        r10: 0,
        r9: 0,
        r8: 0,
        rcx: 0,
        rdx: 0,
        rsi: 0,
        rdi: 0,
        rip: 0,
        cs: 0,
        rflags: 0,
        rsp: 0,
        ss: 0,
        child: take_child(),
    }) };
}

fn park_child(frame: u64) {
    save_regs(frame, addr_of_mut!(PARK));
    unsafe {
        let p = addr_of_mut!(PARK);
        (*p).live = 1;
        (*p).word = 0;
        (*p).child = take_child();
        addr_of_mut!(IN_PARENT).write_volatile(1);
    }
    swap_identity();
}

fn switch_to_parent() -> ! {
    unsafe {
        let l = addr_of_mut!(LIGHT);
        (*l).word = 0;
    }
    resume(addr_of!(LIGHT) as u64);
}

fn switch_to_child() -> ! {
    unsafe {
        let child = addr_of!(PARK).read_volatile().child;
        (*addr_of_mut!(LIGHT)).child = child;
        (*addr_of_mut!(PARK)).live = 0;
        (*addr_of_mut!(PARK)).word = 0;
        addr_of_mut!(IN_PARENT).write_volatile(0);
    }
    swap_identity();
    resume(addr_of!(PARK) as u64);
}

pub fn light_live() -> bool {
    unsafe { addr_of!(LIGHT).read_volatile().live != 0 }
}

/// Kindling will iretq into `realm` after this house call returns.
pub fn kindle(realm: SparkRealm) {
    unsafe {
        let l = addr_of_mut!(LIGHT);
        (*l).child = realm;
        (*l).live = 1;
        addr_of_mut!(SWITCH).write_volatile(SWITCH_KINDLE);
    }
}

fn take_child() -> SparkRealm {
    unsafe { addr_of!(LIGHT).read_volatile().child }
}

/// Guest trap: pool the child and give the Light `-EIO`, or halt if no Light.
/// Never returns.
pub fn guest_went_out() -> ! {
    if !crate::sched::bsp() {
        ap_finished(err(EIO));
    }
    if child_running() {
        let realm = take_child();
        crate::sched::finish_delivered(realm.entry, err(EIO));
        crate::mm::drop_spark(&realm);
        clear_park();
        if !crate::sched::bsp() {
            crate::sched::ap_continue();
        }
        if parent_gone() {
            hcf();
        }
        smoor(err(EIO));
        unsafe { addr_of_mut!(SWITCH).write_volatile(0) };
        resume(addr_of!(LIGHT) as u64);
    }
    hcf();
}

/// The Light's spawn receives `word` in rax.
pub fn smoor(word: u64) {
    restore_parent();
    unsafe {
        let l = addr_of_mut!(LIGHT);
        (*l).word = word;
        (*l).live = 0;
        addr_of_mut!(SWITCH).write_volatile(SWITCH_SMOOR);
    }
}

fn save_light(frame: u64) {
    save_regs(frame, addr_of_mut!(LIGHT));
}

fn save_regs(frame: u64, l: *mut Light) {
    unsafe {
        let f = frame as *const u64;
        (*l).r11 = f.add(FR_R11).read();
        (*l).r10 = f.add(FR_R10).read();
        (*l).r9 = f.add(FR_R9).read();
        (*l).r8 = f.add(FR_R8).read();
        (*l).rcx = f.add(FR_RCX).read();
        (*l).rdx = f.add(FR_RDX).read();
        (*l).rsi = f.add(FR_RSI).read();
        (*l).rdi = f.add(FR_RDI).read();
        (*l).r15 = f.add(FR_R15).read();
        (*l).r14 = f.add(FR_R14).read();
        (*l).r13 = f.add(FR_R13).read();
        (*l).r12 = f.add(FR_R12).read();
        (*l).rbp = f.add(FR_RBP).read();
        (*l).rbx = f.add(FR_RBX).read();
        (*l).rip = f.add(FR_RIP).read();
        (*l).cs = f.add(FR_CS).read();
        (*l).rflags = f.add(FR_RFLAGS).read();
        (*l).rsp = f.add(FR_RSP).read();
        (*l).ss = f.add(FR_SS).read();
        let cr3: u64;
        asm!("mov {}, cr3", out(reg) cr3, options(nostack, preserves_flags));
        (*l).cr3 = cr3;
    }
}

fn house_kindle_enter() -> ! {
    let r = unsafe { addr_of!(LIGHT).read_volatile().child };
    enter_user_in(r.entry, r.cup_top, r.cr3);
}

fn resume(p: u64) -> ! {
    unsafe {
        asm!(
            "mov r9, [r8 + {off_cr3}]",
            "mov cr3, r9",
            "mov ax, 0x23",
            "mov ds, ax",
            "mov es, ax",
            "mov rbx, [r8 + {off_rbx}]",
            "mov rbp, [r8 + {off_rbp}]",
            "mov r12, [r8 + {off_r12}]",
            "mov r13, [r8 + {off_r13}]",
            "mov r14, [r8 + {off_r14}]",
            "mov r15, [r8 + {off_r15}]",
            "mov r9, [r8 + {off_ss}]",
            "push r9",
            "mov r9, [r8 + {off_rsp}]",
            "push r9",
            "mov r9, [r8 + {off_rflags}]",
            "push r9",
            "mov r9, [r8 + {off_cs}]",
            "push r9",
            "mov r9, [r8 + {off_rip}]",
            "push r9",
            "mov rax, [r8 + {off_word}]",
            "mov r11, [r8 + {off_r11}]",
            "mov r10, [r8 + {off_r10}]",
            "mov r9, [r8 + {off_r9}]",
            "mov rcx, [r8 + {off_rcx}]",
            "mov rdx, [r8 + {off_rdx}]",
            "mov rsi, [r8 + {off_rsi}]",
            "mov rdi, [r8 + {off_rdi}]",
            "mov r8, [r8 + {off_r8}]",
            "iretq",
            in("r8") p,
            off_cr3 = const 16u64,
            off_word = const 8u64,
            off_rbx = const 24u64,
            off_rbp = const 32u64,
            off_r12 = const 40u64,
            off_r13 = const 48u64,
            off_r14 = const 56u64,
            off_r15 = const 64u64,
            off_r11 = const 72u64,
            off_r10 = const 80u64,
            off_r9 = const 88u64,
            off_r8 = const 96u64,
            off_rcx = const 104u64,
            off_rdx = const 112u64,
            off_rsi = const 120u64,
            off_rdi = const 128u64,
            off_rip = const 136u64,
            off_cs = const 144u64,
            off_rflags = const 152u64,
            off_rsp = const 160u64,
            off_ss = const 168u64,
            options(noreturn),
        );
    }
}

/// Ring-0 self-test: direct dispatch + a real `int 0xE0` knock.
/// Prints `kindling: house ok` or a `kindling: house FAIL ...` line.
/// On success returns; on failure halts (never returns).
#[cfg(feature = "house-test")]
pub fn self_test() {
    // Direct: yield ok, unknown refuses, wrong fd refuses, spawn null
    // refuses. A hand-place name is `-EPERM` (a leaf is not a program),
    // never success, never `-EAGAIN`.
    let mut fail = 0u64;
    if dispatch(YIELD, 0, 0, 0) != 0 {
        fail = 1;
    }
    if dispatch(0xC0FFEE, 0, 0, 0) != err(ENOSYS) {
        fail = 2;
    }
    if dispatch(WRITE, 7, 0, 0) != err(EPERM) {
        fail = 3;
    }
    if dispatch(READ, 1, 0, 0) != err(EPERM) {
        fail = 14;
    }
    if dispatch(SPAWN, 0, 0, 0) != err(EPERM) {
        fail = 4;
    }
    let ghost = b"x\0";
    let g = dispatch(SPAWN, ghost.as_ptr() as u64, 0, 0);
    if g != err(EPERM) {
        fail = 13;
    }
    // Real gate: `int 0xE0` yield must return 0 in rax.
    let ret: u64;
    unsafe {
        asm!(
            "mov rax, {n}",
            "xor edi, edi",
            "xor esi, esi",
            "xor edx, edx",
            "int 0xE0",
            "mov {out}, rax",
            n = const YIELD,
            out = out(reg) ret,
            out("rcx") _,
            out("r11") _,
            options(nostack),
        );
    }
    if ret != 0 {
        fail = 5;
    }
    // Real gate: `int 0xE0` write "ok\n" to fd 1 must return 3.
    let msg = b"ok\n";
    let w: u64;
    unsafe {
        asm!(
            "mov rax, {n}",
            "mov rdi, 1",
            "mov rsi, {buf}",
            "mov rdx, 3",
            "int 0xE0",
            "mov {out}, rax",
            n = const WRITE,
            buf = in(reg) msg.as_ptr(),
            out = out(reg) w,
            out("rcx") _,
            out("r11") _,
            options(nostack),
        );
    }
    if w != 3 {
        fail = 6;
    }
    // Glass present (VGA on this bowl). Grant stays shut.
    let fl: u64;
    unsafe {
        asm!(
            "mov rax, {n}",
            "xor edi, edi",
            "xor esi, esi",
            "xor edx, edx",
            "int 0xE0",
            "mov {out}, rax",
            n = const FLUSH,
            out = out(reg) fl,
            out("rcx") _,
            out("r11") _,
            options(nostack),
        );
    }
    if fl != 0 {
        fail = 15;
    }
    if dispatch(GRANT, 0, 0, 0) != err(EAGAIN) {
        fail = 16;
    }
    let page = b"the glass is ours\n";
    if dispatch(FLUSH, page.as_ptr() as u64, page.len() as u64, 0) != page.len() as u64 {
        fail = 17;
    }
    // Timer alive? Latch PIT ch0 twice around a spin; a running counter
    // must differ. A dead PIT would hang sleep forever — fail here instead.
    unsafe {
        pout(0x43, 0x00);
        let c1 = pin(0x40) as u16 | ((pin(0x40) as u16) << 8);
        let mut spin = 0u32;
        while spin < 300_000 {
            core::hint::spin_loop();
            spin += 1;
        }
        pout(0x43, 0x00);
        let c2 = pin(0x40) as u16 | ((pin(0x40) as u16) << 8);
        if c1 == c2 {
            fail = 7;
        }
        if pin(0x21) & 1 != 0 {
            fail = 8; // IRQ0 still masked — timer::init did not hold.
        }
        // Virtual wire proof: SVR enabled, LINT0 ExtINT-unmasked, base sane.
        if crate::timer::svr_seen() & 0x100 == 0 {
            fail = 9;
        }
        let lint = crate::timer::lint_seen();
        if lint & 0x10000 != 0 || lint & 0x700 != 0x700 {
            fail = 10;
        }
        let base = crate::timer::apic_base_seen();
        if base & 0xFFFF_F000 != 0xFEE0_0000 {
            fail = 11;
        }
        if base & (1 << 11) == 0 {
            fail = 12; // LAPIC disabled at the MSR — MMIO was a whisper.
        }
    }
    let book = crate::book::self_test();
    if book != 0 {
        fail = book;
    }
    if fail != 0 {
        serial_print("kindling: house FAIL ");
        serial_u64(fail);
        serial_print("\n");
        hcf();
    }
    serial_print("kindling: house ok\n");
}

#[cfg(feature = "house-test")]
unsafe fn pout(port: u16, val: u8) {
    unsafe {
        asm!("out dx, al", in("dx") port, in("al") val, options(nomem, nostack, preserves_flags))
    }
}

#[cfg(feature = "house-test")]
unsafe fn pin(port: u16) -> u8 {
    let v: u8;
    unsafe {
        asm!("in al, dx", out("al") v, in("dx") port, options(nomem, nostack, preserves_flags));
    }
    v
}

// --- CPL3 entry: inits and sparks alike ride this iretq. ---
// RSP0 must already point at the kernel cup (caller sets it), so CPL3
// interrupts land home. Never returns.
//
// `enter_user_in` loads the realm CR3 then iretq. Tale/init keep
// `enter_user` on the shared map (static USTACK, live CR3).

/// Drop to CPL3 at `entry` with this user stack and CR3. Never returns.
pub fn enter_user_in(entry: u64, ustack_top: u64, cr3: u64) -> ! {
    unsafe {
        // NOTE: addresses ride fixed regs — never `in(reg)` (it may pick
        // RSP), never `push {sym}` (that pushes the qword AT the symbol;
        // there is no push-imm64).
        core::arch::asm!(
            "mov cr3, r9",
            "mov ax, 0x23",
            "mov ds, ax",
            "mov es, ax",
            "xor eax, eax",
            "mov fs, ax",
            "mov gs, ax",
            "push {ss}",
            "push r10",
            "push {rflags}",
            "push {cs}",
            "push r11",
            "iretq",
            ss = const crate::gdt::UDATA_RPL3,
            rflags = const 0x202u64,
            cs = const crate::gdt::UCODE_RPL3,
            in("r9") cr3,
            in("r10") ustack_top,
            in("r11") entry,
            options(noreturn),
        );
    }
}

#[cfg(any(feature = "ring3-test", feature = "tale-test"))]
static mut USTACK: [u8; 16384] = [0; 16384];

#[cfg(feature = "tale-test")]
pub fn user_stack() -> (u64, u64) {
    (core::ptr::addr_of!(USTACK) as u64, 16384)
}

#[cfg(any(feature = "ring3-test", feature = "tale-test"))]
pub fn enter_user(entry: u64) -> ! {
    let ustack_top = (core::ptr::addr_of!(USTACK) as u64 + 16384) & !0xF;
    unsafe {
        core::arch::asm!(
            "mov ax, 0x23",
            "mov ds, ax",
            "mov es, ax",
            "xor eax, eax",
            "mov fs, ax",
            "mov gs, ax",
            "push {ss}",
            "push r10",
            "push {rflags}",
            "push {cs}",
            "push r11",
            "iretq",
            ss = const crate::gdt::UDATA_RPL3,
            rflags = const 0x202u64,
            cs = const crate::gdt::UCODE_RPL3,
            in("r10") ustack_top,
            in("r11") entry,
            options(noreturn),
        );
    }
}

// --- Ring-3 init: the first Gleam light. Speaks only via `int 0xE0`. ---
#[cfg(feature = "ring3-test")]
core::arch::global_asm!(
    ".global gleam_init",
    "gleam_init:",
    "mov rax, 2",
    "mov rdi, 1",
    "lea rsi, [rip + 2f]",
    "mov edx, 18",
    "int 0xE0",
    "xor eax, eax",
    "int 0xE0",
    // Sleep 50 ms, then prove a tick passed (timer IRQ + RSP0 from CPL3).
    "mov rax, 4",
    "int 0xE0",
    "mov r12, rax",
    "mov rax, 3",
    "mov rdi, 50",
    "int 0xE0",
    "mov rax, 4",
    "int 0xE0",
    "cmp rax, r12",
    "ja 5f",
    "mov rax, 2",
    "mov rdi, 1",
    "lea rsi, [rip + 6f]",
    "mov edx, 18",
    "int 0xE0",
    "mov rax, 1",
    "mov rdi, 1",
    "int 0xE0",
    "ud2",
    "5:",
    "mov rax, 2",
    "mov rdi, 1",
    "lea rsi, [rip + 8f]",
    "mov edx, 21",
    "int 0xE0",
    "xor eax, eax",
    "int 0xE0",
    "mov rax, 1",
    "xor edi, edi",
    "int 0xE0",
    "ud2",
    "2:",
    ".ascii \"kindling: init ok\\n\"",
    "6:",
    ".ascii \"kindling: no tick\\n\"",
    "8:",
    ".ascii \"kindling: init slept\\n\"",
);

#[cfg(feature = "ring3-test")]
unsafe extern "C" {
    fn gleam_init();
}

/// Drop to CPL3 at `gleam_init` on the private stack. Never returns.
#[cfg(feature = "ring3-test")]
pub fn enter_init(cup_top: u64) -> ! {
    crate::gdt::set_kernel_stack(cup_top);
    enter_user(gleam_init as *const () as u64);
}
