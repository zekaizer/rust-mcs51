#![doc = include_str!("../README.md")]
#![no_std]
#![warn(missing_docs)]

// The macros name the crate `::mcs51`, in its own code and tests too.
extern crate self as mcs51;

pub mod delay;
#[cfg(feature = "embedded-hal")]
mod hal;
pub mod interrupt;
pub mod mem;
pub mod panic;
pub mod power;
mod raw;
pub mod reg51;
pub mod reg52;
pub mod sfr;

pub use mem::{Code, Idata, Xdata};
pub use sfr::{Sfr, SfrBit};

/// The assembly instruction `nop`, one machine cycle. See [`delay`] for more of them.
#[inline(always)]
pub fn nop() {
    raw::nop();
}

/// Marks the function where the program starts.
///
/// ```no_run
/// #[mcs51::entry]
/// fn main() -> ! {
///     loop {}
/// }
/// ```
///
/// The start-up code calls it once, when variables have their values. It takes nothing and never returns:
///
/// ```compile_fail
/// #[mcs51::entry]
/// fn main() {}
/// ```
pub use mcs51_macros::entry;

/// Marks a function as the handler of an interrupt.
///
/// ```
/// use mcs51::reg51::*;
///
/// #[mcs51::interrupt(TIMER0)]
/// fn blink() {
///     P1.toggle_bits(0x01);
/// }
///
/// /// Chips have more than the standard ones: this is the handler at 0x0033.
/// #[mcs51::interrupt(6)]
/// fn adc() {}
/// ```
///
/// The names are those of the 8052: `EXT0`, `TIMER0`, `EXT1`, `TIMER1`, `SERIAL`, `TIMER2` for 0 to 5. The function
/// takes and returns nothing:
///
/// ```compile_fail
/// #[mcs51::interrupt(TIMER0)]
/// fn blink(pin: u8) {}
/// ```
///
/// An interrupt has one handler, a second one does not compile. The handler runs when the bit of the interrupt in `IE`
/// and `EA` are set; see [`interrupt`](mod@interrupt).
pub use mcs51_macros::interrupt;
