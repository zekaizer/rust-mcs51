//! An interrupt has one handler.
#![no_std]
#![no_main]
// REJECT: symbol `__mcs51_vector_1` is already defined

#[mcs51::interrupt(TIMER0)]
fn first() {}

#[mcs51::interrupt(1)]
fn second() {}

#[mcs51::entry]
fn main() -> ! {
    loop {}
}
