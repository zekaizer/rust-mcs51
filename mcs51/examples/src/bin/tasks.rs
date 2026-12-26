//! Blinks a LED on P1.0 and writes to the serial port. Each of the two is written as if it were the only one.
#![no_std]
#![no_main]
// AT 40 ms: P1 = fe
// AT 140 ms: P1 = ff
// AT 240 ms: P1 = fe
// AT 100 ms: uart = hello\r\nhello\r\nhello\r\n

use mcs51::reg51::*;
use mcs51::task::Task;

mcs51::place! {
    /// Interrupts of the timer so far. One byte needs no critical section.
    static TICKS: Idata<u8>;
}

/// 50 ms at 12 MHz, 12 clocks per cycle.
const START: [u8; 2] = 50_000u16.wrapping_neg().to_be_bytes();

#[mcs51::interrupt(TIMER0)]
fn tick() {
    TH0.write(START[0]);
    TL0.write(START[1]);
    TICKS.write(TICKS.read().wrapping_add(1));
}

#[mcs51::task]
fn blink(main: Task<blink>) -> ! {
    loop {
        P1.toggle_bits(0x01);
        let start = TICKS.read();
        until(main, || TICKS.read().wrapping_sub(start) >= 2);
    }
}

#[mcs51::entry]
fn main(blink: Task<blink>) -> ! {
    TMOD.write(0x21); // timer 0 has 16 bits, timer 1 reloads itself
    TF0.set(); // the first interrupt comes at once
    ET0.set();
    TR0.set();
    TH1.write(0xFD); // 11.0592 MHz / 12 / 32 / 3 = 9600 baud
    SCON.write(0x40);
    TR1.set();
    TI.set(); // nothing is being sent
    // SAFETY: not in a critical section.
    unsafe { mcs51::interrupt::enable() };
    loop {
        for &byte in b"hello\r\n" {
            until(blink, || TI.take());
            SBUF.write(byte);
        }
    }
}

/// Lets the other side run until `done`.
#[inline(always)]
fn until(other: Task<blink>, mut done: impl FnMut() -> bool) {
    while !done() {
        // SAFETY: nothing calls this in a critical section.
        unsafe { other.switch() }
    }
}
