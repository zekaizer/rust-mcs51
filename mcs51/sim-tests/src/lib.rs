//! What the programs of the simulator tests share: results at XDATA 0x7C00, where `run.py` looks.
#![no_std]

use mcs51::Xdata;
use mcs51::mem::Plain;

mcs51::place! {
    static NEXT: Xdata<u16> = 0x7C00;
    static ZERO: Xdata<u8>;
}

/// Writes a result behind the last one.
pub fn put<T: Plain>(value: T) {
    let at = NEXT.read();
    // SAFETY: the linker script keeps the RAM of the program below 0x4000.
    unsafe { Xdata::new(at) }.write(value);
    NEXT.write(at + size_of::<T>() as u16);
}

/// 0, but the compiler does not know it.
pub fn zero() -> u8 {
    ZERO.read()
}
