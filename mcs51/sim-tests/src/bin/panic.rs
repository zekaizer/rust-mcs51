//! A bounds check that fails: what a panic does and what it costs.
#![no_std]
#![no_main]
// AT 5 ms: P1 = ee
// AT 5 ms: IE = 00

use core::cell::Cell;
use critical_section::Mutex;
use mcs51::reg51::*;
use mcs51_sim_tests::zero;

static VALUES: Mutex<[Cell<u8>; 4]> = Mutex::new([const { Cell::new(0) }; 4]);

mcs51::panic_code!(P1 = 0xEE);

#[mcs51::entry]
fn main() -> ! {
    // SAFETY: not in a critical section.
    unsafe { mcs51::interrupt::enable() };
    let index = zero().wrapping_sub(1) as usize; // 255
    critical_section::with(|cs| VALUES.borrow(cs)[index].set(1));
    P1.write(0x01);
    mcs51::panic::halt()
}
