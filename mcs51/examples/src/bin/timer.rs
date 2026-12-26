//! Timer 0 interrupts every 50 ms and counts; the main loop shows the count on P1.
#![no_std]
#![no_main]
// XFAIL: the backend does not make interrupt vectors
// AT 40 ms: P1 = 01
// AT 120 ms: P1 = 03
// AT 1030 ms: P1 = 15

use core::cell::Cell;
use critical_section::Mutex;
use mcs51::reg51::*;
use mcs51::{entry, interrupt};

static TICKS: Mutex<Cell<u16>> = Mutex::new(Cell::new(0));

/// 50 ms at 12 MHz, 12 clocks per cycle.
const START: [u8; 2] = 50_000u16.wrapping_neg().to_be_bytes();

#[interrupt(TIMER0)]
fn tick() {
    TH0.write(START[0]);
    TL0.write(START[1]);
    critical_section::with(|cs| TICKS.borrow(cs).update(|n| n + 1));
}

#[entry]
fn main() -> ! {
    TMOD.write(0x01); // timer 0, 16 bits
    TF0.set(); // the first interrupt comes at once
    ET0.set();
    TR0.set();
    // SAFETY: not in a critical section.
    unsafe { mcs51::interrupt::enable() };
    loop {
        let ticks = critical_section::with(|cs| TICKS.borrow(cs).get());
        P1.write(ticks as u8);
    }
}
