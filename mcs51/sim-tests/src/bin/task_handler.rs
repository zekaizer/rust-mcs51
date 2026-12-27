//! A handler interrupts `main` and a task anywhere, also in the function that all three call. The two take turns in
//! another function that both call.
#![no_std]
#![no_main]
// WHENEVER TF0: P1 = 02

use mcs51::reg51::*;
use mcs51::task::Task;
use mcs51_sim_tests::zero;

mcs51::place! {
    static SUMS: Idata<[u8; 2]>;
    static OF_HANDLER: Idata<u8> = SUM_5;
}

mcs51::panic_code!(P1 = 0xEE);

/// What `sum` returns for 5.
const SUM_5: u8 = 4 * 5 + 6;

#[inline(never)]
fn sum(seed: u8) -> u8 {
    let mut numbers = [seed; 4];
    for (number, i) in numbers.iter_mut().zip(0..) {
        *number += i;
    }
    let first = usize::from(zero());
    (0..4).map(|i| numbers[(first + i) % 4]).sum()
}

#[mcs51::interrupt(TIMER0)]
fn event() {
    OF_HANDLER.write(sum(5 + zero()));
}

/// Twice `sum(seed)`. After each the other one runs.
#[inline(never)]
fn turn(seed: u8, other: Task<blink>) -> u8 {
    let mut sums = [0; 2];
    for i in zero()..2 {
        sums[usize::from(i)] = sum(seed);
        // SAFETY: not in a critical section.
        unsafe { other.switch() }
    }
    let first = usize::from(zero());
    sums[first] + sums[1 - first]
}

#[mcs51::task]
fn blink(main: Task<blink>) -> ! {
    SUMS.at(1).write(turn(2, main));
    loop {
        // SAFETY: not in a critical section.
        unsafe { main.switch() }
    }
}

#[mcs51::entry]
fn main(blink: Task<blink>) -> ! {
    ET0.set();
    // SAFETY: not in a critical section.
    unsafe { mcs51::interrupt::enable() };
    SUMS.at(0).write(turn(1, blink));
    // SAFETY: as above.
    unsafe { blink.switch() };
    let good = SUMS.read() == [2 * 10, 2 * 14] && OF_HANDLER.read() == SUM_5;
    P1.write(if good { 0x02 } else { 0x03 });
    mcs51::panic::halt()
}
