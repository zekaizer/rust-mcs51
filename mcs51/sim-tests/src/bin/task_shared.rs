//! Two tasks wait in the same function, each with locals of its own in it.
#![no_std]
#![no_main]
// AT 5 ms: xdata 7c00 = 11 21 12 22 13 23
// XFAIL(xdata): want 11 21 12 22 13 23

use mcs51::reg51::P1;
use mcs51::task::Task;
use mcs51_sim_tests::{put, zero};

mcs51::panic_code!(P1 = 0xEE);

#[mcs51::task]
fn first(main: Task<first>) -> ! {
    // SAFETY: not in a critical section.
    turns(0x11 + zero(), &mut || unsafe { main.switch() })
}

#[mcs51::task]
fn second(main: Task<second>) -> ! {
    // SAFETY: not in a critical section.
    turns(0x21 + zero(), &mut || unsafe { main.switch() })
}

#[inline(never)]
fn turns(start: u8, wait: &mut dyn FnMut()) -> ! {
    let mut numbers = [0; 3];
    for (number, n) in numbers.iter_mut().zip(start..) {
        *number = n;
    }
    for i in (zero()..3).cycle() {
        put(numbers[usize::from(i)]);
        wait();
    }
    unreachable!()
}

#[mcs51::entry]
fn main(first: Task<first>, second: Task<second>) -> ! {
    for _ in 0..3 {
        // SAFETY: not in a critical section.
        unsafe {
            first.switch();
            second.switch();
        }
    }
    mcs51::panic::halt()
}
