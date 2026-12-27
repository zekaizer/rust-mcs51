//! `idle_until` in a critical section would never end, or end the section.
#![no_std]
#![no_main]
// AT 5 ms: P1 = ee
// AT 5 ms: PCON = 00

use mcs51::reg51::P1;
use mcs51::{interrupt, power};

mcs51::panic_code!(P1 = 0xEE);

#[mcs51::entry]
fn main() -> ! {
    // SAFETY: not in a critical section.
    unsafe { interrupt::enable() };
    critical_section::with(|_| power::idle_until(|_| false));
    P1.write(0x01);
    mcs51::panic::halt()
}
