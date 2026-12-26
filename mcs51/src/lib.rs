#![doc = include_str!("../README.md")]
#![no_std]
#![warn(missing_docs)]

// The macros name the crate `::mcs51`, in its own code and tests too.
extern crate self as mcs51;

pub mod delay;
pub mod fmt;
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

/// Writes text and numbers to a [`fmt::Write`], without `core::fmt`.
///
/// ```
/// # struct Out(Vec<u8>);
/// # impl mcs51::fmt::Write for Out { fn write_byte(&mut self, byte: u8) { self.0.push(byte) } }
/// # let mut out = Out(vec![]);
/// let name = "x";
/// mcs51::uwrite!(out, "{name} = {} = 0x{:04X}", -31, 0x2Au16);
/// # assert_eq!(out.0, b"x = -31 = 0x002A");
/// ```
///
/// A value is `{}` or `{name}`; it needs [`fmt::Display`]. `{:x}` and `{:X}` write an integer in hexadecimal, with a
/// number of digits like `{:04x}` filled up with zeros. There is nothing else, and the format is checked when
/// compiling:
///
/// ```compile_fail
/// # struct Out; impl mcs51::fmt::Write for Out { fn write_byte(&mut self, _: u8) {} }
/// mcs51::uwrite!(Out, "{}", 1u8, 2u8);
/// ```
/// ```compile_fail
/// # struct Out; impl mcs51::fmt::Write for Out { fn write_byte(&mut self, _: u8) {} }
/// mcs51::uwrite!(Out, "{:?}", 1u8);
/// ```
pub use mcs51_macros::uwrite;

/// [`uwrite!`] with `\r\n` at the end.
pub use mcs51_macros::uwriteln;
