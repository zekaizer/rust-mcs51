//! What tasks cost: 4 bytes in all, 12 for the start of each task, 7 for each switch.
#![no_std]
#![no_main]
// AT 5 ms: P1 = 02
// SIZE <= 37

use mcs51::reg51::P1;
use mcs51::task::Task;

mcs51::panic_code!(P1 = 0xEE);

#[mcs51::task]
fn first(main: Task<first>) -> ! {
    loop {
        P1.write(0x02);
        // SAFETY: not in a critical section.
        unsafe { main.switch() };
    }
}

#[mcs51::entry]
fn main(first: Task<first>) -> ! {
    loop {
        // SAFETY: not in a critical section.
        unsafe { first.switch() };
    }
}
