//! `idle_until` notices an interrupt whenever it comes, also between the check and the sleep.
#![no_std]
#![no_main]
// WHENEVER TF0: P1 = 02

use core::cell::Cell;
use critical_section::Mutex;
use mcs51::reg51::*;
use mcs51::{interrupt, power};

static HAPPENED: Mutex<Cell<bool>> = Mutex::new(Cell::new(false));

mcs51::panic_code!(P1 = 0xEE);

#[interrupt(TIMER0)]
fn event() {
    critical_section::with(|cs| HAPPENED.borrow(cs).set(true));
}

#[mcs51::entry]
fn main() -> ! {
    ET0.set();
    // SAFETY: not in a critical section.
    unsafe { interrupt::enable() };
    P1.write(0x01);
    power::idle_until(|cs| HAPPENED.borrow(cs).get());
    P1.write(if interrupt::is_enabled() { 0x02 } else { 0xEE });
    mcs51::panic::halt()
}
