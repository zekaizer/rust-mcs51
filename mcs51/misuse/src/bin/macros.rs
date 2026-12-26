//! What the macros refuse themselves.
#![no_std]
#![no_main]
// REJECT: #[entry] needs a function of the form `fn name() -> ! { ... }`
// REJECT: #[interrupt] needs a function of the form `fn name() { ... }`
// REJECT: an interrupt has a number from 0 to 31
// REJECT: expected the number of the interrupt or its name
// REJECT: a table in program memory needs a value
// REJECT: a variable in internal RAM starts as zero: write its value in `main`
// REJECT: `{:?}` is not supported
// REJECT: 1 times `{}`, but 2 values

mcs51::place! { static TABLE: Code<[u8; 2]>; }
mcs51::place! { static COUNT: Idata<u8> = 3; }

#[mcs51::interrupt(TIMER0)]
fn with_argument(_: u8) {}

#[mcs51::interrupt(TIMER1)]
fn with_result() -> u8 {
    0
}

#[mcs51::interrupt(32)]
fn beyond_the_vectors() {}

#[mcs51::interrupt(TIMER9)]
fn unknown() {}

fn print(mut out: impl mcs51::fmt::Write) {
    mcs51::uwrite!(out, "{:?}", 1u8);
    mcs51::uwrite!(out, "{}", 1u8, 2u8);
}

#[mcs51::entry]
fn main() {}
