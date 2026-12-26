//! Sends a greeting over the serial port: 9600 baud with a crystal of 11.0592 MHz.
#![no_std]
#![no_main]

use mcs51::power::idle;
use mcs51::reg51::*;

#[mcs51::entry]
fn main() -> ! {
    TMOD.write(0x20); // timer 1 reloads itself
    TH1.write(0xFD); // 11.0592 MHz / 12 / 32 / 3 = 9600
    SCON.write(0x40); // 8 bits
    TR1.set();
    for letter in b"Hello, 8051!\r\n" {
        SBUF.write(*letter);
        while !TI.take() {}
    }
    loop {
        idle();
    }
}
