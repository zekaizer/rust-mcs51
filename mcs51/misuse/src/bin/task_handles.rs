//! What a task and its handle do not allow.
#![no_std]
#![no_main]
// REJECT: #[task] takes no arguments: the task has the name of its function
// REJECT: #[task] needs a function of the form `fn name(main: Task<name>) -> ! { ... }`
// REJECT: expected `u8`, found `Task<_>`
// REJECT: call to unsafe function `Task::<T>::switch` is unsafe
// REJECT: call to unsafe function `Task::<T>::start` is unsafe
// REJECT: cannot be shared between threads safely
// REJECT: cannot be sent between threads safely
// REJECT: expected `Task<blink>`, found `Task<other>`

use core::cell::Cell;
use critical_section::Mutex;
use mcs51::task::Task;

#[mcs51::task(32)]
fn with_a_size(_: Task<with_a_size>) -> ! {
    loop {}
}

#[mcs51::task]
fn that_returns(_: Task<that_returns>) {}

#[mcs51::task]
fn blink(_: Task<blink>) -> ! {
    loop {}
}

#[mcs51::task]
fn other(main: Task<other>) -> ! {
    wait(main);
    loop {}
}

fn wait(main: Task<blink>) {
    main.switch();
    Task::<blink>::start();
}

/// A handler could take it from here.
static HANDLE: Option<Task<blink>> = None;
static IN_A_MUTEX: Mutex<Cell<Option<Task<blink>>>> = Mutex::new(Cell::new(None));

#[mcs51::entry]
fn main(_: u8) -> ! {
    loop {}
}
