//! `main` decides at run time which of two tasks goes on.
#![no_std]
#![no_main]
// AT 5 ms: xdata 7c00 = 11 21 12 13 22 23

use mcs51::reg51::*;
use mcs51::task::Task;
use mcs51_sim_tests::{put, zero};

mcs51::panic_code!(P1 = 0xEE);

#[mcs51::task]
fn first(main: Task<first>) -> ! {
    let mut n = 0x11 + zero();
    loop {
        put(n);
        n += 1;
        // SAFETY: not in a critical section.
        unsafe { main.switch() }
    }
}

#[mcs51::task]
fn second(main: Task<second>) -> ! {
    let mut n = 0x21 + zero();
    loop {
        put(n);
        n += 1;
        // SAFETY: not in a critical section.
        unsafe { main.switch() }
    }
}

#[inline(never)]
fn go_on(turn: u8, first: Task<first>, second: Task<second>) {
    // SAFETY: not in a critical section.
    unsafe {
        match turn {
            0 => first.switch(),
            _ => second.switch(),
        }
    }
}

#[mcs51::entry]
fn main(first: Task<first>, second: Task<second>) -> ! {
    for turn in [0, 1, 0, 0, 1, 1] {
        go_on(turn + zero(), first, second);
    }
    mcs51::panic::halt()
}
