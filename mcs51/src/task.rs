//! Tasks: functions that take turns, each with a stack of its own.
//!
//! A job that has to wait can be written from top to bottom, although something else runs in the meantime. This program
//! blinks a LED and writes to the serial port:
//!
//! ```no_run
//! # #![no_main]
//! # extern crate mcs51;
//! use core::cell::Cell;
//! use critical_section::Mutex;
//! use mcs51::reg51::*;
//! use mcs51::task::Task;
//!
//! static TICKS: Mutex<Cell<u8>> = Mutex::new(Cell::new(0));
//!
//! #[mcs51::interrupt(TIMER0)]
//! fn tick() {
//!     critical_section::with(|cs| TICKS.borrow(cs).update(|t| t.wrapping_add(1)));
//! }
//!
//! #[mcs51::task]
//! fn blink(main: Task<blink>) -> ! {
//!     let ticks = || critical_section::with(|cs| TICKS.borrow(cs).get());
//!     loop {
//!         P1.toggle_bits(0x01);
//!         let start = ticks();
//!         until(main, || ticks().wrapping_sub(start) >= 100);
//!     }
//! }
//!
//! #[mcs51::entry]
//! fn main(blink: Task<blink>) -> ! {
//!     // ... sets up the timer and the serial port ...
//!     loop {
//!         for &byte in b"hello\r\n" {
//!             until(blink, || TI.take());
//!             SBUF.write(byte);
//!         }
//!     }
//! }
//!
//! /// Lets the other side run until `done`.
//! #[inline(always)]
//! fn until(other: Task<blink>, mut done: impl FnMut() -> bool) {
//!     while !done() {
//!         // SAFETY: nothing calls this in a critical section.
//!         unsafe { other.switch() }
//!     }
//! }
//! ```
//!
//! # How it works
//!
//! The parameters of the function with [`entry`](crate::entry) say which tasks the program has. Each is ready to begin
//! when `main` starts, and begins with the first switch to it. From then on [`switch`](Task::switch) always means "the
//! other side": in `main` it goes on with the task, in the task with `main`. It returns when the other side switches
//! back. Nothing else changes who runs; there is no scheduler. With more tasks, `main` is one: it switches to each of
//! them in the order that the program needs.
//!
//! A task takes one byte of internal RAM and its stack. The linker computes the size of the stack and places it; what it
//! cannot compute, the profile says in `[tasks.NAME]`, with the name of the function.
//!
//! A switch keeps no registers for the side that stops. A function that switches and then returns saves those of its
//! caller first: up to 22 bytes on the stack, and about 100 bytes of code that all such functions share. A function that
//! never returns does not. So a function that waits, such as `until`, is best inlined into the task.
//!
//! # What tasks share
//!
//! From one switch to the next, no other task runs. So what only tasks share needs no critical section: a variable made
//! with [`place!`](crate::place) is enough, of any size. What an interrupt handler uses as well needs one, in the tasks
//! as in `main`: a `Mutex<Cell<_>>`, or a `Mutex<RefCell<_>>` whose borrow ends before the switch.
//!
//! A static that tasks share must be `Sync`, as for handlers, and there is no other way to give a value to a task. So
//! what is not `Send` stays with the task that made it. The handle [`Task`] itself is not `Send`, which keeps it out of
//! interrupt handlers.
//!
//! The bit `EA` does not belong to a task: a switch leaves it as it is.

use crate::raw;
use core::marker::PhantomData;

/// The other side of a task: in `main` the task `T`, in the task the one that switched to it.
///
/// `T` has the name of the function with [`#[mcs51::task]`](macro@crate::task). See the [module](self) for an example.
pub struct Task<T>(PhantomData<*mut T>);

impl<T> Clone for Task<T> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Task<T> {}

impl<T: Definition> Task<T> {
    /// Makes the task ready to begin.
    ///
    /// [`entry`](crate::entry) does this for the parameters of `main`. Only a program that starts in another way needs
    /// this function.
    ///
    /// # Safety
    ///
    /// Not after the first switch to the task, and not in an interrupt handler.
    #[inline(always)]
    pub unsafe fn start() -> Self {
        unsafe { raw::task_start(T::SAVED_SP, T::STACK, first::<T>) };
        Task(PhantomData)
    }

    /// Lets the other side run until it switches back.
    ///
    /// Every other task may run in the meantime, and every variable that others can reach may change.
    ///
    /// # Safety
    ///
    /// Not in a critical section: the others would run in it, with access to what it protects.
    #[inline(always)]
    pub unsafe fn switch(self) {
        // Of the two sides, the one that stops leaves its stack pointer in the place where it found the other.
        unsafe { raw::direct_write(T::SAVED_SP, raw::task_switch(raw::direct_read(T::SAVED_SP))) }
    }
}

/// What [`#[mcs51::task]`](macro@crate::task) makes of a function. Nothing else implements it.
///
/// # Safety
///
/// `SAVED_SP` is a byte in `.mcs51.data1` that belongs to this task, and `STACK` the symbol that the linker gives to the
/// start of its stack.
pub unsafe trait Definition: Sized {
    #[doc(hidden)]
    const SAVED_SP: *mut u8;
    #[doc(hidden)]
    const STACK: unsafe extern "C" fn();
    #[doc(hidden)]
    fn run(task: Task<Self>) -> !;
}

/// The first function of a task. It gets the stack pointer of the side that switched to it. Only the switch calls it.
#[doc(hidden)]
pub type First = unsafe extern "C" fn(u8) -> !;

#[doc(hidden)]
pub unsafe extern "C" fn first<T: Definition>(sp: u8) -> ! {
    unsafe { raw::direct_write(T::SAVED_SP, sp) };
    T::run(Task(PhantomData))
}
