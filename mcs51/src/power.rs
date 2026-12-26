//! Modes in which the processor stops, through `PCON`.

use crate::reg51::PCON;
#[cfg(feature = "critical-section")]
use crate::{interrupt, raw};
#[cfg(feature = "critical-section")]
use critical_section::CriticalSection;

/// Stops the processor until an interrupt. Timers and the serial port go on.
///
/// Without an enabled interrupt only a reset ends it. An interrupt that comes right before this function does not end
/// it either. To wait for something that a handler does, take `idle_until`, which has no such gap.
#[inline(always)]
pub fn idle() {
    PCON.set_bits(0x01);
}

/// Stops the oscillator. Only a reset ends it, on some chips an external interrupt as well.
#[inline(always)]
pub fn power_down() {
    PCON.set_bits(0x02);
}

/// Waits in idle mode until `done` returns `true`.
///
/// ```no_run
/// use core::cell::Cell;
/// use critical_section::Mutex;
/// use mcs51::power;
///
/// static RECEIVED: Mutex<Cell<Option<u8>>> = Mutex::new(Cell::new(None));
///
/// #[mcs51::interrupt(SERIAL)]
/// fn serial() {
///     // ... puts the byte into RECEIVED ...
/// }
///
/// power::idle_until(|cs| RECEIVED.borrow(cs).get().is_some());
/// ```
///
/// `done` runs in a critical section, at the beginning and after each interrupt. The section ends together with the
/// beginning of the sleep, so an interrupt that comes after the check ends the sleep. What `done` waits for has to come
/// from a handler: nothing else makes it run again.
///
/// # Panics
///
/// If interrupts are disabled, as in a critical section: the wait would never end.
#[cfg(feature = "critical-section")]
#[inline(always)]
pub fn idle_until(mut done: impl FnMut(CriticalSection<'_>) -> bool) {
    if !interrupt::is_enabled() {
        interrupts_are_disabled();
    }
    loop {
        interrupt::disable();
        // SAFETY: interrupts stay disabled until `done` has returned.
        if done(unsafe { CriticalSection::new() }) {
            break;
        }
        // SAFETY: they were enabled at the beginning, so no critical section is around this function.
        unsafe { raw::irq_enable_idle() };
    }
    // SAFETY: as above.
    unsafe { interrupt::enable() };
}

#[cfg(feature = "critical-section")]
#[cold]
fn interrupts_are_disabled() -> ! {
    panic!("idle with interrupts disabled")
}
