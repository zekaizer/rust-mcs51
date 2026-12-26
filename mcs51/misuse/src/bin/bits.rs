//! Registers that have no bits, and bits that compiled code relies on.
#![no_std]
#![no_main]
// REJECT: only registers at addresses divisible by 8 and the bytes 0x20 to 0x2F of internal RAM have bits
// REJECT: a register has the bits 0 to 7
// REJECT: a bit of PSW, or EA, breaks compiled code or critical sections

use mcs51::SfrBit;
use mcs51::reg51::{P1, TMOD};

mcs51::sfr! {
    unsafe {
        pub SCON2 = 0x9A { RI2 = 0 };
        pub P4 = 0xC0 { INT8 = 8 };
    }
}

const ENABLE: SfrBit<0xA8, 7> = unsafe { SfrBit::new() };

#[mcs51::entry]
fn main() -> ! {
    TMOD.bit::<0>().set();
    P1.bit::<8>().set();
    RI2.set();
    INT8.set();
    ENABLE.set();
    loop {}
}
