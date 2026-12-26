//! `main` sleeps while there is nothing to do, and the task waits for an interrupt, whenever that comes.
#![no_std]
#![no_main]
// WHENEVER TF0: P1 = 02

use core::cell::Cell;
use critical_section::Mutex;
use mcs51::reg51::*;
use mcs51::task::Task;
use mcs51::{interrupt, power};

/// Since `main` has let the task run.
static HAPPENED: Mutex<Cell<bool>> = Mutex::new(Cell::new(false));
static EVENTS: Mutex<Cell<u8>> = Mutex::new(Cell::new(0));

mcs51::panic_code!(P1 = 0xEE);

#[interrupt(TIMER0)]
fn event() {
    critical_section::with(|cs| {
        EVENTS.borrow(cs).update(|n| n + 1);
        HAPPENED.borrow(cs).set(true);
    });
}

#[mcs51::task]
fn first(main: Task<first>) -> ! {
    P1.write(0x01);
    while critical_section::with(|cs| EVENTS.borrow(cs).get()) == 0 {
        // SAFETY: not in a critical section.
        unsafe { main.switch() };
    }
    P1.write(0x02);
    mcs51::panic::halt()
}

#[mcs51::entry]
fn main(first: Task<first>) -> ! {
    ET0.set();
    // SAFETY: not in a critical section.
    unsafe { interrupt::enable() };
    loop {
        // SAFETY: as above.
        unsafe { first.switch() };
        power::idle_until(|cs| HAPPENED.borrow(cs).take());
    }
}
