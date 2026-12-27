//! A delay longer than three nested loops.
#![no_std]
#![no_main]
// REJECT: too many cycles for one delay: repeat a shorter one

#[mcs51::entry]
fn main() -> ! {
    mcs51::delay::cycles::<40_000_000>();
    loop {}
}
