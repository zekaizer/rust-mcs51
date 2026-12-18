//! The hook images (`hook`, `hook_shim`): fixed checks over the 16 input bytes.

const MAILBOX: *mut u8 = xtcore::map::MAILBOX as usize as *mut u8;
const INBUF: *const u8 = xtcore::map::INBUF as usize as *const u8;

#[inline(never)]
fn sum16_mmio(base: *const u8, len: u8) -> u16 {
    let mut acc: u16 = 0;
    let mut i: u8 = 0;
    while i < len {
        let b = unsafe { core::ptr::read_volatile(base.add(i as usize)) };
        acc = acc.wrapping_add(b as u16);
        i += 1;
    }
    acc
}

#[inline(never)]
fn classify(x: u8) -> u8 {
    match x {
        0 => 0xA0,
        1..=9 => 0xA1,
        0x3C | 0xC3 => 0xA2,
        _ => 0xAF,
    }
}

#[inline(never)]
fn mix32(a: u16, b: u16) -> u32 {
    ((a as u32) << 16 | b as u32).rotate_left(5) ^ 0x1234_5678
}

static LUT: [u8; 8] = [1, 2, 4, 8, 16, 32, 64, 128];

#[inline(never)]
fn lut(i: u8) -> u8 {
    LUT[i as usize] // bounds-checked: i comes from MMIO
}

fn put(off: usize, v: u8) {
    unsafe { core::ptr::write_volatile(MAILBOX.add(off), v) }
}

pub fn run() {
    let s = sum16_mmio(INBUF, 16);
    put(0, (s >> 8) as u8);
    put(1, s as u8);
    let first = unsafe { core::ptr::read_volatile(INBUF) };
    put(2, classify(first));
    put(3, classify(unsafe { core::ptr::read_volatile(INBUF.add(8)) }));
    let m = mix32(s, 0xBEEF);
    put(4, (m >> 24) as u8);
    put(5, (m >> 16) as u8);
    put(6, (m >> 8) as u8);
    put(7, m as u8);
    put(8, lut(unsafe { core::ptr::read_volatile(INBUF.add(1)) } & 7));
}
