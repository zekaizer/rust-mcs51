//! Sends a greeting over the serial port: 9600 baud with a crystal of 11.0592 MHz. A LED at P1.0 is on meanwhile.
#![no_std]
#![no_main]

use mcs51::power::idle;
use mcs51::reg51::*;

/// How many letters are out. Only the test reads it, so the program writes it as volatile: the compiler drops a variable
/// that nobody reads.
#[unsafe(no_mangle)]
static mut SENT: u8 = 0;

#[mcs51::entry]
fn main() -> ! {
    TMOD.write(0x20); // timer 1 reloads itself
    TH1.write(0xFD); // 11.0592 MHz / 12 / 32 / 3 = 9600
    SCON.write(0x40); // 8 bits
    TR1.set();

    let led = P1.bit::<0>();
    led.clear();
    for (sent, letter) in (1..).zip(b"Hello, 8051!\r\n") {
        SBUF.write(*letter);
        while !TI.take() {}
        // SAFETY: nothing else in the program uses it.
        unsafe { (&raw mut SENT).write_volatile(sent) };
    }
    led.set();
    loop {
        idle();
    }
}
