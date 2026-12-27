//! Addresses beyond the end of a memory, and text that its end mark cannot hold.
#![no_std]
#![no_main]
// REJECT: reaches beyond the end of the memory
// REJECT: text of `uwrite!` cannot contain `\0`; use `write_byte`

use mcs51::{Idata, Xdata};

const LAST: Xdata<u16> = unsafe { Xdata::new(0xFFFF) };
const UPPER: Idata<[u8; 16]> = unsafe { Idata::new(0xF8) };

struct Port;

impl mcs51::fmt::Write for Port {
    fn write_byte(&mut self, byte: u8) {
        mcs51::reg51::P1.write(byte);
    }
}

#[mcs51::entry]
fn main() -> ! {
    LAST.write(1);
    UPPER.at(0).write(1);
    mcs51::uwrite!(Port, "a\0b");
    loop {}
}
