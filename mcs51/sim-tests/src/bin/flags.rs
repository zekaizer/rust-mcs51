//! Bits of a port and of internal RAM, and whole registers.
#![no_std]
#![no_main]
// AT 5 ms: xdata 7c00 = 01 00 01 00  80 00 01  7F 0F 8F 8E
// AT 5 ms: iram 2f = 81
// AT 5 ms: P2 = 8E

use mcs51::reg51::*;
use mcs51::{Idata, SfrBit};
use mcs51_sim_tests::{put, zero};

/// SAFETY: the linker script of the tests places nothing below 0x30.
const FIRST: SfrBit<0x2F, 0> = unsafe { SfrBit::new() };
const LAST: SfrBit<0x2F, 7> = unsafe { SfrBit::new() };
const BYTE: Idata<u8> = unsafe { Idata::new(0x2F) };

mcs51::panic_code!(P1 = 0xEE);

#[mcs51::entry]
fn main() -> ! {
    FIRST.set();
    put(FIRST.is_set() as u8);
    FIRST.toggle();
    put(FIRST.is_set() as u8);
    LAST.write(zero() == 0);
    put(LAST.is_set() as u8);
    LAST.write(zero() != 0);
    put(LAST.is_set() as u8);
    LAST.set();
    put(BYTE.read());
    put(LAST.take() as u8 ^ 1);
    put(LAST.is_clear() as u8);

    let mask = zero() | 0x80;
    P2.clear_bits(mask);
    put(P2.read());
    P2.clear_bits(0x70);
    put(P2.read());
    P2.set_bits(mask);
    put(P2.read());
    P2.toggle_bits(0x01);
    put(P2.read());

    BYTE.write(0x80);
    FIRST.set();
    mcs51::panic::halt()
}
