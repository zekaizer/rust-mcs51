//! Addresses beyond the end of a memory.
#![no_std]
#![no_main]
// REJECT: reaches beyond the end of the memory

use mcs51::{Idata, Xdata};

const LAST: Xdata<u16> = unsafe { Xdata::new(0xFFFF) };
const UPPER: Idata<[u8; 16]> = unsafe { Idata::new(0xF8) };

#[mcs51::entry]
fn main() -> ! {
    LAST.write(1);
    UPPER.at(0).write(1);
    loop {}
}
