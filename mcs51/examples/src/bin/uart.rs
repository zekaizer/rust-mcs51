//! Writes to the serial port: 9600 baud with an 11.0592 MHz crystal.
#![no_std]
#![no_main]
// XFAIL: CODE and XDATA are separate address spaces
// AT 100 ms: uart = 8051 says hello\r\n1 = 0x0001\r\n3 = 0x0003\r\n9 = 0x0009\r\n27 = 0x001b\r\n

use mcs51::{fmt::Write, reg51::*, uwriteln};

struct Serial;

impl Serial {
    fn new() -> Self {
        TMOD.modify(|mode| mode & 0x0F | 0x20); // timer 1 reloads itself
        TH1.write(0xFD); // 11.0592 MHz / 12 / 32 / 3 = 9600
        SCON.write(0x50); // 8 bits, receiver on
        TR1.set();
        TI.set(); // nothing is being sent
        Self
    }
}

impl Write for Serial {
    fn write_byte(&mut self, byte: u8) {
        while !TI.take() {}
        SBUF.write(byte);
    }
}

#[mcs51::entry]
fn main() -> ! {
    let mut serial = Serial::new();
    uwriteln!(serial, "8051 says hello");
    let mut value: u16 = 1;
    loop {
        uwriteln!(serial, "{value} = 0x{value:04x}");
        value = value.wrapping_mul(3);
    }
}
