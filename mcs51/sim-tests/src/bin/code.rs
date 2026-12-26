//! Tables in program memory.
//!
//! The backend addresses a static in CODE with a relocation for XDATA, which the linker refuses.
#![no_std]
#![no_main]
// XFAIL: CODE and XDATA are separate address spaces
// AT 5 ms: xdata 7c00 = 2C  E803 1027  05 07  44332211

use mcs51::Code;
use mcs51::reg51::P1;
use mcs51_sim_tests::{put, zero};

mcs51::place! {
    static WORDS: Code<[u16; 2]> = [1000, 10_000];
    static LONG: Code<u32> = 0x1122_3344;
    static BYTES: Code<[u8; 300]> = {
        let mut t = [0; 300];
        t[299] = 0x2C;
        t
    };
}

/// A table behind a handle that a function takes.
const PRIMES: [Code<[u8; 2]>; 1] = {
    mcs51::place! { static PRIMES: Code<[u8; 2]> = [5, 7]; }
    [PRIMES]
};

mcs51::panic_code!(P1 = 0xEE);

#[mcs51::entry]
fn main() -> ! {
    put(BYTES.at(299 + zero() as usize).read());
    for word in WORDS {
        put(word);
    }
    for prime in PRIMES[zero() as usize] {
        put(prime);
    }
    put(LONG.read());
    mcs51::panic::halt()
}
