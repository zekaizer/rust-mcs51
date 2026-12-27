//! Interrupts: handlers, the global enable bit and critical sections.
//!
//! ```no_run
//! # extern crate mcs51;
//! use core::cell::Cell;
//! use critical_section::Mutex;
//! use mcs51::reg51::*;
//!
//! static TICKS: Mutex<Cell<u16>> = Mutex::new(Cell::new(0));
//!
//! #[mcs51::interrupt(TIMER0)]
//! fn tick() {
//!     critical_section::with(|cs| TICKS.borrow(cs).update(|t| t + 1));
//! }
//!
//! fn start() {
//!     ET0.set();
//!     // SAFETY: not in a critical section.
//!     unsafe { mcs51::interrupt::enable() };
//! }
//! ```
//!
//! State that a handler shares with the rest of the program goes through a critical section on both sides: an interrupt
//! of high priority can interrupt a handler of low priority. The section disables all interrupts and puts `EA` back to
//! what it was, so sections can be nested and used in handlers.
//!
//! Some things need no critical section: a single bit or byte that one side only writes and the other only reads, such
//! as a flag in [`SfrBit`](crate::SfrBit), one byte in [`Idata`](crate::Idata), or an `AtomicBool`, `AtomicU8` or
//! `AtomicI8` of `core`. The atomic types have `load` and `store` only: a change such as `fetch_add` is more than one
//! instruction and does not compile.

use crate::raw;
use crate::reg51::EA;

/// Disables all interrupts.
///
/// Prefer `critical_section::with`, which restores the state. No access to memory moves across this function.
#[inline(always)]
pub fn disable() {
    raw::irq_disable();
}

/// Enables the interrupts whose own bits in `IE` are set.
///
/// # Safety
///
/// Not in a critical section: this ends it for code that relies on it.
#[inline(always)]
pub unsafe fn enable() {
    unsafe { raw::irq_enable() }
}

/// Whether interrupts are enabled, `EA`.
#[inline(always)]
pub fn is_enabled() -> bool {
    EA.is_set()
}

#[cfg(all(feature = "critical-section", target_arch = "mcs51"))]
mod critical_section_impl {
    use crate::raw;
    use critical_section::{Impl, RawRestoreState, set_impl};

    struct AllInterrupts;
    set_impl!(AllInterrupts);

    // SAFETY: there is one core, and `raw` keeps memory accesses inside the section.
    unsafe impl Impl for AllInterrupts {
        #[inline(always)]
        unsafe fn acquire() -> RawRestoreState {
            raw::irq_save()
        }
        #[inline(always)]
        unsafe fn release(was_enabled: RawRestoreState) {
            unsafe { raw::irq_restore(was_enabled) }
        }
    }
}
