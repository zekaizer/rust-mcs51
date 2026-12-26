//! Variables in internal RAM.
#![no_std]
#![no_main]
// AT 5 ms: xdata 7c00 = 00  01 02 03 04  0A000000  FC  2C01

use mcs51::Idata;
use mcs51::reg51::P1;
use mcs51_sim_tests::put;

mcs51::place! {
    static BYTES: Idata<[u8; 4]>;
    static LONG: Idata<u32>;
    static COUNT: Idata<u8>;
    static START: Idata<u16> = 300;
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
    put(START.read());
    mcs51::panic::halt()
}
