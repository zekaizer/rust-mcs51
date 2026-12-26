//! `uwrite!` at the ends of the ranges of the integers.
#![no_std]
#![no_main]
// XFAIL: CODE and XDATA are separate address spaces
// AT 200 ms: uart = 0 7 10 255|-128 127|0 65535 10000|-32768|0 4294967295 1000000000|-2147483648|true false|a\n{x}\r\n0 0a FF|0abc 100|0000BEEF 12345678|ff\r\n
// AT 200 ms: xdata 7c00 = 01

use mcs51::fmt::Write;
use mcs51::reg51::*;
use mcs51::{uwrite, uwriteln};
use mcs51_sim_tests::{put, zero};

struct Serial;

impl Write for Serial {
    fn write_byte(&mut self, byte: u8) {
        while !TI.take() {}
        SBUF.write(byte);
    }
}

mcs51::panic_code!(P1 = 0xEE);

#[mcs51::entry]
fn main() -> ! {
    TMOD.write(0x20);
    TH1.write(0xFF);
    PCON.set_bits(0x80);
    SCON.write(0x42);
    TR1.set();
    let mut out = Serial;
    let zero = zero();
    uwrite!(out, "{zero} {} {} {}|", 7u8 + zero, 10 + zero, 255 - zero);
    uwrite!(out, "{} {}|", i8::MIN + zero as i8, i8::MAX - zero as i8);
    let zero = zero as u16;
    uwrite!(out, "{zero} {} {}|{}|", u16::MAX - zero, 10_000 + zero, i16::MIN + zero as i16);
    let zero = zero as u32;
    uwrite!(out, "{zero} {} {}|{}|", u32::MAX - zero, 1_000_000_000 + zero, i32::MIN + zero as i32);
    uwriteln!(out, "{} {}|a\n{{x}}", zero == 0, zero == 1);
    uwrite!(out, "{:x} {:02x} {:X}|{:04x} {:x}|", 0u8, 10u8, 255u8, 0xABCu16, 0x100u16);
    uwriteln!(out, "{:08X} {:x}|{:x}", 0xBEEFu32, 0x1234_5678u32, -1i8);
    put(1u8);
    mcs51::panic::halt()
}
