//! A program has one task of a name.
#![no_std]
#![no_main]
// REJECT: symbol `__mcs51_task_blink` is already defined

use mcs51::task::Task;

#[mcs51::task]
fn blink(_: Task<blink>) -> ! {
    loop {}
}

mod other {
    use mcs51::task::Task;

    #[mcs51::task]
    pub fn blink(_: Task<blink>) -> ! {
        loop {}
    }
}

#[mcs51::entry]
fn main(_: Task<blink>, _: Task<other::blink>) -> ! {
    loop {}
}
