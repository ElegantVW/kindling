//! The book — keepers, sealed twice. House calls 11–14, and 16 to open.
//!
//! Leaves `hands` and `twin` carry the same roster. A random hall key seals
//! them (different label, so the ciphertexts differ). Each keeper's word
//! hides that hall key in the clear directory. The hall asks for a word
//! before it lists names. Wax (missing or 716 zeros) is an empty book.
//! A non-zero seal that the word does not open stays shut.

use crate::start::serial_print;

pub const ROLL: u64 = 11;
pub const ENLIST: u64 = 12;
pub const CHOOSE: u64 = 13;
pub const DISMISS: u64 = 14;
pub const UNLOCK: u64 = 16;

pub const SEAL_LEN: usize = 716;
const CLEAR_LEN: usize = 384;
const NONCE_LEN: usize = 12;
const CT_LEN: usize = 304;
const TAG_LEN: usize = 16;
const NONCE_AT: usize = CLEAR_LEN;
const CT_AT: usize = CLEAR_LEN + NONCE_LEN;
const TAG_AT: usize = CT_AT + CT_LEN;
const SLOTS: usize = 8;
const NAME_LEN: usize = 32;
const SALT_LEN: usize = 16;
const FLAG_LIVE: u8 = 1;
const MAGIC: [u8; 4] = *b"KHB2";
const WORD_MAX: usize = 63;
/// Stretch. One pass of SHA-256 is a fast guess. 256 rounds still answers
/// inside the hall's window on an unoptimized build.
const WORD_ROUNDS: u32 = 256;

const EPERM: u64 = 1;
const ENOENT: u64 = 2;
const EIO: u64 = 5;
const EAGAIN: u64 = 11;
const EEXIST: u64 = 17;
const ENODEV: u64 = 19;
const EINVAL: u64 = 22;

const _: () = assert!(CLEAR_LEN + NONCE_LEN + CT_LEN + TAG_LEN == SEAL_LEN);
const _: () = assert!(8 + SLOTS * 33 <= CT_LEN);
const _: () = assert!(SLOTS * (SALT_LEN + 32) == CLEAR_LEN);

fn err(n: u64) -> u64 {
    0u64.wrapping_sub(n)
}

#[derive(Clone, Copy)]
struct Slot {
    flags: u8,
    name: [u8; NAME_LEN],
    salt: [u8; SALT_LEN],
    /// hall key XOR the word mask. Zeros when the slot is empty.
    wrap: [u8; 32],
}

#[derive(Clone, Copy)]
struct Book {
    vol: u32,
    slots: [Slot; SLOTS],
}

const fn empty_slot() -> Slot {
    Slot {
        flags: 0,
        name: [0; NAME_LEN],
        salt: [0; SALT_LEN],
        wrap: [0; 32],
    }
}

static HANDS_NAME: [u8; 6] = *b"hands\0";
static TWIN_NAME: [u8; 5] = *b"twin\0";
static HAND_NAME: [u8; 5] = *b"hand\0";

static mut HANDS_SEAL: [u8; SEAL_LEN] = [0; SEAL_LEN];
static mut TWIN_SEAL: [u8; SEAL_LEN] = [0; SEAL_LEN];
static mut OPEN: bool = false;
static mut HALL: [u8; 32] = [0; 32];
static mut CACHED: Book = Book {
    vol: 0,
    slots: [empty_slot(); SLOTS],
};
static mut NONCE_SEQ: u64 = 1;

fn speak(s: &'static str) {
    serial_print(s);
    crate::glass::put_bytes(s.as_ptr(), s.len() as u64);
}

fn split() -> u64 {
    speak("the book is split\n");
    err(EIO)
}

fn shut() -> u64 {
    speak("the book stays shut\n");
    err(ENODEV)
}

fn all_zero(b: &[u8]) -> bool {
    let mut i = 0usize;
    while i < b.len() {
        if b[i] != 0 {
            return false;
        }
        i += 1;
    }
    true
}

fn eq_bytes(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut d = 0u8;
    let mut i = 0usize;
    while i < a.len() {
        d |= a[i] ^ b[i];
        i += 1;
    }
    d == 0
}

fn copy_bytes(dst: &mut [u8], src: &[u8]) {
    let n = dst.len().min(src.len());
    let mut i = 0usize;
    while i < n {
        dst[i] = src[i];
        i += 1;
    }
}

fn zero_bytes(dst: &mut [u8]) {
    let mut i = 0usize;
    while i < dst.len() {
        dst[i] = 0;
        i += 1;
    }
}

fn xor32(a: &[u8; 32], b: &[u8; 32]) -> [u8; 32] {
    let mut o = [0u8; 32];
    let mut i = 0usize;
    while i < 32 {
        o[i] = a[i] ^ b[i];
        i += 1;
    }
    o
}

fn mask_key(word: &[u8], salt: &[u8; SALT_LEN], vol: u32) -> [u8; 32] {
    let mut msg = [0u8; SALT_LEN + 4];
    copy_bytes(&mut msg, salt);
    let v = vol.to_le_bytes();
    msg[SALT_LEN] = v[0];
    msg[SALT_LEN + 1] = v[1];
    msg[SALT_LEN + 2] = v[2];
    msg[SALT_LEN + 3] = v[3];
    crate::sha256::pbkdf2(word, &msg, WORD_ROUNDS)
}

fn side_key(hall: &[u8; 32], label: &[u8]) -> [u8; 32] {
    crate::sha256::hmac(hall, label)
}

fn take_cstr(ptr: u64, cap: usize) -> Result<([u8; 64], usize), u64> {
    if ptr == 0 || cap == 0 || cap > 63 {
        return Err(EPERM);
    }
    let mut buf = [0u8; 64];
    let mut n = 0usize;
    loop {
        let b = unsafe { ((ptr + n as u64) as *const u8).read_volatile() };
        if b == 0 {
            break;
        }
        if n >= cap || !(0x20..=0x7E).contains(&b) {
            return Err(EPERM);
        }
        buf[n] = b;
        n += 1;
    }
    if n == 0 {
        return Err(EINVAL);
    }
    Ok((buf, n))
}

fn glean_leaf(name: &[u8], buf: &mut [u8]) -> Result<u64, u64> {
    let n = crate::cairn::glean(
        name.as_ptr() as u64,
        buf.as_mut_ptr() as u64,
        buf.len() as u64,
    );
    if (n as i64) < 0 {
        Err(n.wrapping_neg())
    } else {
        Ok(n)
    }
}

fn stow_leaf(name: &[u8], buf: &[u8]) -> Result<u64, u64> {
    let n = crate::cairn::stow(name.as_ptr() as u64, buf.as_ptr() as u64, buf.len() as u64);
    if (n as i64) < 0 {
        Err(n.wrapping_neg())
    } else {
        Ok(n)
    }
}

fn word_fails() -> u64 {
    speak("the word fails\n");
    err(EPERM)
}

fn rdrand_fill(dst: &mut [u8]) -> bool {
    let mut off = 0usize;
    while off < dst.len() {
        let Some(v) = crate::cpu::rdrand_u64() else {
            return false;
        };
        let b = v.to_le_bytes();
        let mut i = 0usize;
        while i < 8 && off < dst.len() {
            dst[off] = b[i];
            off += 1;
            i += 1;
        }
    }
    true
}

fn fresh_nonce(out: &mut [u8; NONCE_LEN]) -> bool {
    if !rdrand_fill(out) {
        return false;
    }
    let seq = unsafe {
        let s = core::ptr::addr_of!(NONCE_SEQ).read();
        core::ptr::addr_of_mut!(NONCE_SEQ).write(s.wrapping_add(1));
        s
    };
    let b = seq.to_le_bytes();
    out[8] ^= b[0];
    out[9] ^= b[1];
    out[10] ^= b[2];
    out[11] ^= b[3];
    true
}

enum Load {
    Empty,
    Locked,
    Live(Book),
}

enum Tried {
    Live(Book),
    Split,
    No,
}

fn write_dir(book: &Book, out: &mut [u8]) {
    let mut i = 0usize;
    while i < SLOTS {
        let at = i * (SALT_LEN + 32);
        copy_bytes(&mut out[at..at + SALT_LEN], &book.slots[i].salt);
        copy_bytes(&mut out[at + SALT_LEN..at + SALT_LEN + 32], &book.slots[i].wrap);
        i += 1;
    }
}

fn pack_inner(book: &Book, pt: &mut [u8; CT_LEN]) {
    zero_bytes(pt);
    pt[0] = MAGIC[0];
    pt[1] = MAGIC[1];
    pt[2] = MAGIC[2];
    pt[3] = MAGIC[3];
    let v = book.vol.to_le_bytes();
    pt[4] = v[0];
    pt[5] = v[1];
    pt[6] = v[2];
    pt[7] = v[3];
    let mut i = 0usize;
    while i < SLOTS {
        let at = 8 + i * 33;
        pt[at] = book.slots[i].flags;
        copy_bytes(&mut pt[at + 1..at + 1 + NAME_LEN], &book.slots[i].name);
        i += 1;
    }
}

fn book_from(pt: &[u8; CT_LEN], dir: &[u8]) -> Option<Book> {
    if pt[0] != MAGIC[0] || pt[1] != MAGIC[1] || pt[2] != MAGIC[2] || pt[3] != MAGIC[3] {
        return None;
    }
    let vol = u32::from_le_bytes([pt[4], pt[5], pt[6], pt[7]]);
    if vol != crate::usb::volume_id() {
        return None;
    }
    let mut book = empty_book();
    book.vol = vol;
    let mut i = 0usize;
    while i < SLOTS {
        let at = 8 + i * 33;
        let d = i * (SALT_LEN + 32);
        book.slots[i].flags = pt[at];
        copy_bytes(&mut book.slots[i].name, &pt[at + 1..at + 1 + NAME_LEN]);
        copy_bytes(&mut book.slots[i].salt, &dir[d..d + SALT_LEN]);
        copy_bytes(&mut book.slots[i].wrap, &dir[d + SALT_LEN..d + SALT_LEN + 32]);
        i += 1;
    }
    Some(book)
}

fn roster_eq(a: &Book, b: &Book) -> bool {
    if a.vol != b.vol {
        return false;
    }
    let mut i = 0usize;
    while i < SLOTS {
        if a.slots[i].flags != b.slots[i].flags || !eq_bytes(&a.slots[i].name, &b.slots[i].name) {
            return false;
        }
        i += 1;
    }
    true
}

fn open_ct(seal: &[u8; SEAL_LEN], key: &[u8; 32], pt: &mut [u8; CT_LEN]) -> bool {
    let mut nonce = [0u8; NONCE_LEN];
    let mut tag = [0u8; TAG_LEN];
    copy_bytes(&mut nonce, &seal[NONCE_AT..CT_AT]);
    copy_bytes(&mut tag, &seal[TAG_AT..]);
    crate::aes::gcm_open(key, &nonce, &seal[CT_AT..TAG_AT], &tag, pt)
}

fn seal_side(book: &Book, hall: &[u8; 32], label: &[u8], out: &mut [u8; SEAL_LEN]) -> bool {
    zero_bytes(out);
    write_dir(book, out);
    let mut nonce = [0u8; NONCE_LEN];
    if !fresh_nonce(&mut nonce) {
        return false;
    }
    let mut pt = [0u8; CT_LEN];
    pack_inner(book, &mut pt);
    let key = side_key(hall, label);
    let tag = {
        let ct = &mut out[CT_AT..TAG_AT];
        match crate::aes::gcm_seal(&key, &nonce, &pt, ct) {
            Some(t) => t,
            None => return false,
        }
    };
    copy_bytes(&mut out[NONCE_AT..CT_AT], &nonce);
    copy_bytes(&mut out[TAG_AT..], &tag);
    true
}

fn try_hall(hall: &[u8; 32]) -> Tried {
    let hands = unsafe { &*core::ptr::addr_of!(HANDS_SEAL) };
    let twin = unsafe { &*core::ptr::addr_of!(TWIN_SEAL) };
    let mut pt1 = [0u8; CT_LEN];
    let mut pt2 = [0u8; CT_LEN];
    let kh = side_key(hall, b"kindling-hands");
    let kt = side_key(hall, b"kindling-twin");
    let hok = open_ct(hands, &kh, &mut pt1);
    let tok = open_ct(twin, &kt, &mut pt2);
    if hok && tok {
        match (book_from(&pt1, &hands[..CLEAR_LEN]), book_from(&pt2, &hands[..CLEAR_LEN])) {
            (Some(a), Some(b)) if roster_eq(&a, &b) => Tried::Live(a),
            _ => Tried::Split,
        }
    } else if hok || tok {
        Tried::Split
    } else {
        Tried::No
    }
}

/// `None` is a disk error after retries. `Some(0)` is missing or a zero-length leaf.
fn glean_one(name: &[u8], buf: &mut [u8]) -> Option<u64> {
    let mut t = 0u8;
    while t < 3 {
        zero_bytes(buf);
        match glean_leaf(name, buf) {
            Ok(n) => return Some(n),
            Err(e) if e == ENOENT => {
                zero_bytes(buf);
                return Some(0);
            }
            Err(_) => {
                if crate::timer::clock_live() {
                    crate::timer::sleep_ms(50);
                }
                t = t.saturating_add(1);
            }
        }
    }
    None
}

fn side_wax(n: u64, buf: &[u8]) -> bool {
    n == 0 || (n == SEAL_LEN as u64 && all_zero(buf))
}

fn cache_open(book: &Book, hall: &[u8; 32]) {
    unsafe {
        core::ptr::addr_of_mut!(HALL).write(*hall);
        core::ptr::addr_of_mut!(CACHED).write(*book);
        core::ptr::addr_of_mut!(OPEN).write(true);
    }
}

fn cache_shut() {
    unsafe {
        core::ptr::addr_of_mut!(OPEN).write(false);
        zero_bytes(&mut *core::ptr::addr_of_mut!(HALL));
    }
}

fn is_open() -> bool {
    unsafe { core::ptr::addr_of!(OPEN).read() }
}

fn hall_key() -> [u8; 32] {
    unsafe { core::ptr::addr_of!(HALL).read() }
}

/// The leaf seal. `Plain` when there is no keeper. `Shut` when a keeper
/// exists and the word has not been given. `Open` is the hall key, which
/// is not stored on the disk in the clear.
pub enum LeafDoor {
    Plain,
    Shut,
    Open([u8; 32]),
}

static mut SEALED: bool = false;

fn set_sealed(v: bool) {
    unsafe { core::ptr::addr_of_mut!(SEALED).write(v) };
}

fn sealed() -> bool {
    unsafe { core::ptr::addr_of!(SEALED).read() }
}

/// Read the book once at boot. Quiet: a missing book is not a split.
/// Must not run from inside a leaf read or write. Those share the seal buffers.
pub fn notice() {
    set_sealed(false);
    if !crate::cpu::has_aes_ni() || !crate::cpu::has_rdrand() {
        return;
    }
    let hands = unsafe { &mut *core::ptr::addr_of_mut!(HANDS_SEAL) };
    let twin = unsafe { &mut *core::ptr::addr_of_mut!(TWIN_SEAL) };
    zero_bytes(hands);
    zero_bytes(twin);
    let (Some(a), Some(b)) = (glean_one(&HANDS_NAME, hands), glean_one(&TWIN_NAME, twin)) else {
        return;
    };
    if side_wax(a, hands) || side_wax(b, twin) {
        return;
    }
    if a == SEAL_LEN as u64 && b == SEAL_LEN as u64 && eq_bytes(&hands[..CLEAR_LEN], &twin[..CLEAR_LEN])
    {
        set_sealed(true);
    }
}

pub fn leaf_door() -> LeafDoor {
    if is_open() {
        let key = hall_key();
        if all_zero(&key) {
            return LeafDoor::Shut;
        }
        return LeafDoor::Open(key);
    }
    if sealed() {
        LeafDoor::Shut
    } else {
        LeafDoor::Plain
    }
}

fn cached() -> Book {
    unsafe { core::ptr::addr_of!(CACHED).read() }
}

/// Disk shape only. A word is required before a non-wax seal becomes a roster.
fn load() -> Result<Load, u64> {
    if is_open() {
        return Ok(Load::Live(cached()));
    }
    if !crate::cpu::has_aes_ni() || !crate::cpu::has_rdrand() {
        return Err(shut());
    }
    let hands = unsafe { &mut *core::ptr::addr_of_mut!(HANDS_SEAL) };
    let twin = unsafe { &mut *core::ptr::addr_of_mut!(TWIN_SEAL) };
    zero_bytes(hands);
    zero_bytes(twin);
    let gh = glean_one(&HANDS_NAME, hands);
    let gt = glean_one(&TWIN_NAME, twin);
    let (Some(a), Some(b)) = (gh, gt) else {
        return Err(split());
    };
    // A lone leaf, or wax the image builder planted, is an empty book.
    if side_wax(a, hands) || side_wax(b, twin) {
        if (a != 0 && a != SEAL_LEN as u64) || (b != 0 && b != SEAL_LEN as u64) {
            return Err(split());
        }
        return Ok(Load::Empty);
    }
    if a != SEAL_LEN as u64 || b != SEAL_LEN as u64 {
        return Err(split());
    }
    set_sealed(true);
    // The clear directories are the same bytes. A torn twin fails closed.
    if !eq_bytes(&hands[..CLEAR_LEN], &twin[..CLEAR_LEN]) {
        return Err(split());
    }
    Ok(Load::Locked)
}

fn save(book: &Book) -> Result<(), u64> {
    if !crate::cpu::has_aes_ni() || !crate::cpu::has_rdrand() {
        return Err(shut());
    }
    let hall = hall_key();
    if all_zero(&hall) {
        return Err(shut());
    }
    let mut b = *book;
    b.vol = crate::usb::volume_id();
    let hands = unsafe { &mut *core::ptr::addr_of_mut!(HANDS_SEAL) };
    let twin = unsafe { &mut *core::ptr::addr_of_mut!(TWIN_SEAL) };
    if !seal_side(&b, &hall, b"kindling-hands", hands) || !seal_side(&b, &hall, b"kindling-twin", twin)
    {
        return Err(shut());
    }
    if eq_bytes(hands, twin) {
        return Err(split());
    }
    match stow_leaf(&HANDS_NAME, hands) {
        Ok(n) if n == SEAL_LEN as u64 => {}
        Ok(_) => {
            speak("the ink will not hold\n");
            wax_pair();
            return Err(err(EIO));
        }
        Err(e) => {
            wax_pair();
            return ink_miss(e);
        }
    }
    match stow_leaf(&TWIN_NAME, twin) {
        Ok(n) if n == SEAL_LEN as u64 => Ok(()),
        Ok(_) => {
            speak("the ink will not hold\n");
            wax_pair();
            Err(err(EIO))
        }
        Err(e) => {
            wax_pair();
            ink_miss(e)
        }
    }
}

/// Best-effort: both leaves wax so a miss cannot split the next roll.
fn wax_pair() {
    cache_shut();
    let hands = unsafe { &mut *core::ptr::addr_of_mut!(HANDS_SEAL) };
    let twin = unsafe { &mut *core::ptr::addr_of_mut!(TWIN_SEAL) };
    zero_bytes(hands);
    zero_bytes(twin);
    let _ = stow_leaf(&HANDS_NAME, hands);
    let _ = stow_leaf(&TWIN_NAME, twin);
}

fn live_count(book: &Book) -> usize {
    let mut n = 0usize;
    let mut i = 0usize;
    while i < SLOTS {
        if book.slots[i].flags & FLAG_LIVE != 0 {
            n += 1;
        }
        i += 1;
    }
    n
}

fn find_name(book: &Book, name: &[u8; NAME_LEN]) -> Option<usize> {
    let mut i = 0usize;
    while i < SLOTS {
        if book.slots[i].flags & FLAG_LIVE != 0 && eq_bytes(&book.slots[i].name, name) {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn pad_name(src: &[u8]) -> [u8; NAME_LEN] {
    let mut n = [0u8; NAME_LEN];
    copy_bytes(&mut n, src);
    n
}

fn ink_miss(e: u64) -> Result<(), u64> {
    // Size miss already named the leaf. Wrong volume stays quiet.
    if e != EPERM {
        speak("the ink will not hold\n");
    }
    Err(err(e))
}

fn ink_hand(name: &[u8; NAME_LEN]) -> Result<(), u64> {
    // Greeting only. A miss stays quiet — the word already passed.
    match stow_leaf(&HAND_NAME, name) {
        Ok(n) if n == NAME_LEN as u64 => Ok(()),
        Ok(_) => Err(err(EIO)),
        Err(e) => Err(err(e)),
    }
}

fn empty_book() -> Book {
    Book {
        vol: crate::usb::volume_id(),
        slots: [empty_slot(); SLOTS],
    }
}

fn fresh_hall() -> bool {
    let mut hall = [0u8; 32];
    if !rdrand_fill(&mut hall) || all_zero(&hall) {
        return false;
    }
    unsafe { core::ptr::addr_of_mut!(HALL).write(hall) };
    true
}

fn remember(book: &Book) {
    cache_open(book, &hall_key());
}

/// Copy occupied names into `buf` as 32-byte records. Returns the count.
pub fn roll(buf: u64, len: u64) -> u64 {
    if buf == 0 || len < (SLOTS * NAME_LEN) as u64 {
        return err(EPERM);
    }
    match load() {
        Err(e) => e,
        Ok(Load::Empty) => 0,
        Ok(Load::Locked) => err(EAGAIN),
        Ok(Load::Live(book)) => {
            let mut n = 0u64;
            let mut i = 0usize;
            while i < SLOTS {
                if book.slots[i].flags & FLAG_LIVE != 0 {
                    let dst = buf + n * NAME_LEN as u64;
                    let mut k = 0usize;
                    while k < NAME_LEN {
                        unsafe {
                            ((dst + k as u64) as *mut u8).write_volatile(book.slots[i].name[k]);
                        }
                        k += 1;
                    }
                    n += 1;
                }
                i += 1;
            }
            n
        }
    }
}

pub fn enlist(name_ptr: u64, word_ptr: u64, confirm_ptr: u64) -> u64 {
    let (nb, nl) = match take_cstr(name_ptr, 31) {
        Ok(v) => v,
        Err(e) => return err(e),
    };
    let (wb, wl) = match take_cstr(word_ptr, WORD_MAX) {
        Ok(v) => v,
        Err(e) => return err(e),
    };
    let (cb, cl) = match take_cstr(confirm_ptr, WORD_MAX) {
        Ok(v) => v,
        Err(e) => return err(e),
    };
    if nl == 0 || wl == 0 || cl == 0 {
        return err(EINVAL);
    }
    if wl != cl || !eq_bytes(&wb[..wl], &cb[..cl]) {
        return err(EINVAL);
    }
    let name = pad_name(&nb[..nl]);
    let word = &wb[..wl];
    let mut book = match load() {
        Err(e) => return e,
        Ok(Load::Locked) => return err(EAGAIN),
        Ok(Load::Empty) => {
            if !fresh_hall() {
                return shut();
            }
            empty_book()
        }
        Ok(Load::Live(b)) => b,
    };
    if find_name(&book, &name).is_some() {
        speak("that hand is taken\n");
        return err(EEXIST);
    }
    let mut slot = None;
    let mut i = 0usize;
    while i < SLOTS {
        if book.slots[i].flags & FLAG_LIVE == 0 {
            slot = Some(i);
            break;
        }
        i += 1;
    }
    let Some(i) = slot else {
        speak("the book is full\n");
        return err(EPERM);
    };
    let mut salt = [0u8; SALT_LEN];
    if !rdrand_fill(&mut salt) {
        return shut();
    }
    let vol = crate::usb::volume_id();
    let mask = mask_key(word, &salt, vol);
    let wrap = xor32(&hall_key(), &mask);
    if all_zero(&wrap) {
        return shut();
    }
    book.slots[i].flags = FLAG_LIVE;
    book.slots[i].name = name;
    book.slots[i].salt = salt;
    book.slots[i].wrap = wrap;
    if let Err(e) = save(&book) {
        return e;
    }
    remember(&book);
    let _ = ink_hand(&name);
    0
}

fn check_word(slot: &Slot, word: &[u8], vol: u32) -> bool {
    if slot.flags & FLAG_LIVE == 0 || all_zero(&slot.wrap) {
        return false;
    }
    let mask = mask_key(word, &slot.salt, vol);
    eq_bytes(&xor32(&slot.wrap, &mask), &hall_key())
}

/// House call 16. A sealed book stays shut until a keeper's word opens it.
pub fn unlock(word_ptr: u64) -> u64 {
    let (wb, wl) = match take_cstr(word_ptr, WORD_MAX) {
        Ok(v) => v,
        Err(e) => return err(e),
    };
    if is_open() {
        return 0;
    }
    match load() {
        Err(e) => e,
        Ok(Load::Empty) | Ok(Load::Live(_)) => 0,
        Ok(Load::Locked) => match open_word(&wb[..wl]) {
            Tried::Live(book) => {
                remember(&book);
                0
            }
            Tried::Split => split(),
            Tried::No => word_fails(),
        },
    }
}

fn open_word(word: &[u8]) -> Tried {
    let vol = crate::usb::volume_id();
    let hands = unsafe { &*core::ptr::addr_of!(HANDS_SEAL) };
    let mut saw_split = false;
    let mut i = 0usize;
    while i < SLOTS {
        let at = i * (SALT_LEN + 32);
        let mut salt = [0u8; SALT_LEN];
        let mut wrap = [0u8; 32];
        copy_bytes(&mut salt, &hands[at..at + SALT_LEN]);
        copy_bytes(&mut wrap, &hands[at + SALT_LEN..at + SALT_LEN + 32]);
        if !all_zero(&wrap) {
            let hall = xor32(&wrap, &mask_key(word, &salt, vol));
            match try_hall(&hall) {
                Tried::Live(book) => {
                    unsafe { core::ptr::addr_of_mut!(HALL).write(hall) };
                    return Tried::Live(book);
                }
                Tried::Split => saw_split = true,
                Tried::No => {}
            }
        }
        i += 1;
    }
    if saw_split {
        Tried::Split
    } else {
        Tried::No
    }
}

pub fn choose(name_ptr: u64, word_ptr: u64) -> u64 {
    let (nb, nl) = match take_cstr(name_ptr, 31) {
        Ok(v) => v,
        Err(e) => return err(e),
    };
    let (wb, wl) = match take_cstr(word_ptr, WORD_MAX) {
        Ok(v) => v,
        Err(e) => return err(e),
    };
    let name = pad_name(&nb[..nl]);
    let book = match load() {
        Err(e) => return e,
        Ok(Load::Locked) => return err(EAGAIN),
        Ok(Load::Empty) => return err(ENOENT),
        Ok(Load::Live(b)) => b,
    };
    let Some(i) = find_name(&book, &name) else {
        return word_fails();
    };
    let vol = crate::usb::volume_id();
    if !check_word(&book.slots[i], &wb[..wl], vol) {
        return word_fails();
    }
    let _ = ink_hand(&name);
    0
}

pub fn dismiss(name_ptr: u64, word_ptr: u64) -> u64 {
    let (nb, nl) = match take_cstr(name_ptr, 31) {
        Ok(v) => v,
        Err(e) => return err(e),
    };
    let (wb, wl) = match take_cstr(word_ptr, WORD_MAX) {
        Ok(v) => v,
        Err(e) => return err(e),
    };
    let name = pad_name(&nb[..nl]);
    let mut book = match load() {
        Err(e) => return e,
        Ok(Load::Locked) => return err(EAGAIN),
        Ok(Load::Empty) => return err(ENOENT),
        Ok(Load::Live(b)) => b,
    };
    let Some(i) = find_name(&book, &name) else {
        return word_fails();
    };
    if live_count(&book) <= 1 {
        speak("the last hand stays\n");
        return err(EPERM);
    }
    let vol = crate::usb::volume_id();
    if !check_word(&book.slots[i], &wb[..wl], vol) {
        return word_fails();
    }
    book.slots[i] = empty_slot();
    match save(&book) {
        Ok(()) => {
            remember(&book);
            0
        }
        Err(e) => e,
    }
}

#[cfg(feature = "house-test")]
pub fn self_test() -> u64 {
    let empty = crate::sha256::hash(b"");
    let want_empty: [u8; 32] = [
        0xe3, 0xb0, 0xc4, 0x42, 0x98, 0xfc, 0x1c, 0x14, 0x9a, 0xfb, 0xf4, 0xc8, 0x99, 0x6f, 0xb9,
        0x24, 0x27, 0xae, 0x41, 0xe4, 0x64, 0x9b, 0x93, 0x4c, 0xa4, 0x95, 0x99, 0x1b, 0x78, 0x52,
        0xb8, 0x55,
    ];
    if empty != want_empty {
        return 20;
    }
    let abc = crate::sha256::hash(b"abc");
    let want_abc: [u8; 32] = [
        0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae, 0x22,
        0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61, 0xf2, 0x00,
        0x15, 0xad,
    ];
    if abc != want_abc {
        return 21;
    }
    if !crate::cpu::has_aes_ni() {
        return 0;
    }
    let key = [0u8; 32];
    let block = [0u8; 16];
    let Some(out) = crate::aes::ecb_block(&key, &block) else {
        return 22;
    };
    let want_ecb: [u8; 16] = [
        0xdc, 0x95, 0xc0, 0x78, 0xa2, 0x40, 0x89, 0x89, 0xad, 0x48, 0xa2, 0x14, 0x92, 0x84, 0x20,
        0x87,
    ];
    if out != want_ecb {
        return 23;
    }
    let nonce = [0u8; 12];
    let pt = [0u8; 16];
    let mut ct = [0u8; 16];
    let Some(tag) = crate::aes::gcm_seal(&key, &nonce, &pt, &mut ct) else {
        return 24;
    };
    let want_ct: [u8; 16] = [
        0xce, 0xa7, 0x40, 0x3d, 0x4d, 0x60, 0x6b, 0x6e, 0x07, 0x4e, 0xc5, 0xd3, 0xba, 0xf3, 0x9d,
        0x18,
    ];
    let want_tag: [u8; 16] = [
        0xd0, 0xd1, 0xc8, 0xa7, 0x99, 0x99, 0x6b, 0xf0, 0x26, 0x5b, 0x98, 0xb5, 0xd4, 0x8a, 0xb9,
        0x19,
    ];
    if ct != want_ct || tag != want_tag {
        return 25;
    }
    let mut back = [0u8; 16];
    if !crate::aes::gcm_open(&key, &nonce, &ct, &tag, &mut back) || back != pt {
        return 26;
    }
    let mut bad = tag;
    bad[0] ^= 1;
    if crate::aes::gcm_open(&key, &nonce, &ct, &bad, &mut back) {
        return 27;
    }
    0
}
