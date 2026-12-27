//! Handles at addresses in XDATA and internal RAM, and statics in XDATA.
#![no_std]
#![no_main]
// AT 5 ms: xdata 7c00 = 78563412 3412 12 5634 00 00
// AT 5 ms: xdata 7c0b = 0A 0B 0C 0D  0B 0C 0D 0E
// AT 5 ms: xdata 7c13 = 01 00 00 00 FF EE
// AT 5 ms: iram 90 = 78 56 34 12 AA
// AT 5 ms: xdata 7cf0 = 78 56 34 12 CD AB 00 01 02 03 04 05

use mcs51::reg51::P1;
use mcs51::{Idata, Xdata};
use mcs51_sim_tests::put;

mcs51::place! {
    static BUFFER: Xdata<[u8; 4]>;
    static START: Xdata<[u8; 4]> = [10, 11, 12, 13];
}

const REGISTERS: Xdata<[u8; 12]> = unsafe { Xdata::new(0x7CF0) };
const WORD: Xdata<u32> = unsafe { REGISTERS.cast() };
const UPPER: Idata<u32> = unsafe { Idata::new(0x90) };
const LAST: Idata<u8> = unsafe { Idata::new(0x94) };

mcs51::panic_code!(P1 = 0xEE);

#[mcs51::entry]
fn main() -> ! {
    // One value under several types
    WORD.write(0x1234_5678);
    put(WORD.read());
    put(unsafe { WORD.cast::<u16>().add(1) }.read());
    put(REGISTERS.at(3).read());
    put(unsafe { REGISTERS.at(1).cast::<u16>() }.read());
    unsafe { REGISTERS.at(4).cast::<u16>() }.write(0xABCD);
    let mut value = 0;
    for place in unsafe { REGISTERS.at(6).cast::<[u8; 6]>() } {
        place.write(value);
        value += 1;
    }
    put(REGISTERS.get(12).is_some() as u8);
    put(BUFFER.at(3).read()); // cleared by the start-up code

    // With a value, without one, a loop over both
    let mut i = 0;
    while let Some(from) = START.get(i) {
        BUFFER.at(i).write(from.read());
        put(START.at(i).read());
        i += 1;
    }
    for place in BUFFER {
        put(place.read() + 1);
    }

    // Internal RAM
    UPPER.write(1);
    put(UPPER.read());
    put(0xEEFF_u16);
    UPPER.write(WORD.read());
    LAST.write(0xAA);
    mcs51::panic::halt()
}
