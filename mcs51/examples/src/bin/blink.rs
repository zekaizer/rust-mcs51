//! Blinks a LED on P1.0, on for 100 ms and off for 100 ms with a 12 MHz crystal.
#![no_std]
#![no_main]

use mcs51::{delay::Delay, reg51::P1};

// AT 50 ms: P1 = fe
// AT 150 ms: P1 = ff
// AT 250 ms: P1 = fe

/// 12 MHz, 12 clocks per machine cycle
const DELAY: Delay<1_000_000> = Delay;

#[mcs51::entry]
fn main() -> ! {
    let led = P1.bit::<0>();
    loop {
        led.toggle();
        DELAY.ms(100);
    }
}
