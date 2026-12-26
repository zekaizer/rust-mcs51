//! Two tasks and `main` take turns, each inside a function that waits. What they hold in registers and in memory survives
//! the turns of the others.
#![no_std]
#![no_main]
// AT 5 ms: xdata 7c00 = 01 11 21  02 12 22  03 13 23
// AT 5 ms: xdata 7c09 = 0F 5F AF  82

use mcs51::reg51::*;
use mcs51::task::Task;
use mcs51_sim_tests::{put, zero};

mcs51::place! {
    static SUMS: Xdata<[u8; 2]>;
}

mcs51::panic_code!(P1 = 0xEE);

#[mcs51::task]
fn first(main: Task<first>) -> ! {
    // SAFETY: not in a critical section.
    let sum = turns_of_first(0x11 + zero(), || unsafe { main.switch() });
    SUMS.at(0).write(sum);
    loop {
        // SAFETY: as above.
        unsafe { main.switch() }
    }
}

#[mcs51::task]
fn second(main: Task<second>) -> ! {
    // SAFETY: not in a critical section.
    let sum = turns_of_second(0x21 + zero(), || unsafe { main.switch() });
    SUMS.at(1).write(sum);
    loop {
        // SAFETY: as above.
        unsafe { main.switch() }
    }
}

/// A function of its own for each task: `task_shared` has one that both use.
macro_rules! turns {
    ($($name:ident)*) => { $(
        #[inline(never)]
        fn $name(start: u8, mut wait: impl FnMut()) -> u8 {
            let mut numbers = [0; 5];
            for (number, n) in numbers.iter_mut().zip(start..) {
                *number = n;
            }
            for i in zero()..3 {
                put(numbers[usize::from(i)]);
                wait();
            }
            numbers.iter().fold(0, |sum: u8, n| sum.wrapping_add(*n))
        }
    )* };
}
turns!(turns_of_main turns_of_first turns_of_second);

#[mcs51::entry]
fn main(first: Task<first>, second: Task<second>) -> ! {
    ET0.set();
    // SAFETY: not in a critical section.
    unsafe { mcs51::interrupt::enable() };
    let sum = turns_of_main(1 + zero(), || {
        // SAFETY: not in a critical section.
        unsafe {
            first.switch();
            second.switch();
        }
    });
    // SAFETY: as above.
    unsafe {
        first.switch();
        second.switch();
    }
    put(sum);
    put(SUMS.read());
    put(IE.read()); // no switch changes it
    mcs51::panic::halt()
}
