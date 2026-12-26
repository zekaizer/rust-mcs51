//! Variables in internal RAM.
//!
//! The backend addresses a static in internal RAM with a relocation for XDATA, which the linker refuses.
#![no_std]
#![no_main]
// XFAIL: CODE and XDATA are separate address spaces
// AT 5 ms: xdata 7c00 = 00  01 02 03 04  0A000000  FC

use mcs51::Idata;
use mcs51::reg51::P1;
use mcs51_sim_tests::put;

mcs51::place! {
    static BYTES: Idata<[u8; 4]>;
    static LONG: Idata<u32>;
    static COUNT: Idata<u8>;
}

mcs51::panic_code!(P1 = 0xEE);

#[mcs51::entry]
fn main() -> ! {
    put(COUNT.read()); // cleared by the start-up code
    for place in BYTES {
        COUNT.write(COUNT.read() + 1);
        place.write(COUNT.read());
    }
    LONG.write(0);
    for place in BYTES {
        put(place.read());
        LONG.write(LONG.read() + place.read() as u32);
    }
    put(LONG.read());
    put(COUNT.read().wrapping_neg());
    mcs51::panic::halt()
}
