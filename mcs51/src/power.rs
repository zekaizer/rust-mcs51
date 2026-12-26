//! Modes in which the processor stops, through `PCON`.

use crate::reg51::PCON;

/// Stops the processor until an interrupt. Timers and the serial port go on.
///
/// Without an enabled interrupt only a reset ends it. An interrupt that comes right before this function does not end
/// it either, so a program that waits for one event needs a periodic interrupt as well.
#[inline(always)]
pub fn idle() {
    PCON.set_bits(0x01);
}

/// Stops the oscillator. Only a reset ends it, on some chips an external interrupt as well.
#[inline(always)]
pub fn power_down() {
    PCON.set_bits(0x02);
}
