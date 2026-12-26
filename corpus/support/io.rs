//! Input and output of a case at fixed places in XDATA. Works whatever memory a plain reference means.
#![no_std]

unsafe extern "Rust" {
    safe fn io_read(address: u16) -> u8;
    safe fn io_write(address: u16, value: u8);
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

static mut POS: u8 = 0;

/// Byte `i` of the 16 input bytes.
#[inline]
pub fn inp(i: u8) -> u8 {
    io_read(0x7D00 + i as u16)
}

/// The little-endian word at input byte `i`.
#[inline]
pub fn in16(i: u8) -> u16 {
    inp(i) as u16 | (inp(i + 1) as u16) << 8
}

/// The first `N` input bytes.
#[inline]
pub fn arr<const N: usize>() -> [u8; N] {
    core::array::from_fn(|i| inp(i as u8))
}

/// Appends a byte to the output.
#[inline]
pub fn put(v: u8) {
    // SAFETY: a case has one thread, and no reference to POS leaves this function.
    unsafe {
        io_write(0x7C00 + POS as u16, v);
        POS += 1;
    }
}

/// Appends a word to the output, low byte first.
#[inline]
pub fn put16(v: u16) {
    put(v as u8);
    put((v >> 8) as u8);
}
