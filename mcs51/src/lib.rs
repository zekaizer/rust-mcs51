#![doc = include_str!("../README.md")]
#![no_std]
#![warn(missing_docs)]

// The macros name the crate `::mcs51`, in its own code and tests too.
extern crate self as mcs51;

pub mod delay;
pub mod ffi;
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
pub mod task;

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
/// The start-up code calls it once, when variables have their values. It never returns:
///
/// ```compile_fail
/// #[mcs51::entry]
/// fn main() {}
/// ```
///
/// Its parameters are the tasks of the program, each a [`Task`](task::Task). Most programs have none. See
/// [`task`](mod@task).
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

/// Marks the function of a task, which takes turns with `main`.
///
/// ```no_run
/// # #![no_main]
/// use mcs51::reg51::P1;
/// use mcs51::task::Task;
///
/// #[mcs51::task]
/// fn blink(main: Task<blink>) -> ! {
///     loop {
///         P1.toggle_bits(0x01);
///         // SAFETY: not in a critical section.
///         unsafe { main.switch() };
///     }
/// }
///
/// #[mcs51::entry]
/// fn main(blink: Task<blink>) -> ! {
///     loop {
///         // ...
///         // SAFETY: not in a critical section.
///         unsafe { blink.switch() };
///     }
/// }
/// ```
///
/// The function never returns. A type of the same name stands for the task, so [`Task<blink>`](task::Task) is the handle
/// for it. `main` gets the handle as a parameter, see [`entry`]; there is no other safe way to one. A type that is no
/// task does not work:
///
/// ```compile_fail
/// #[mcs51::entry]
/// fn main(blink: u8) -> ! {
///     loop {}
/// }
/// ```
///
/// The name is that of the task in the whole program, in the profile and in the report of the linker as well. A second
/// task of the same name does not link. See [`task`](mod@task).
pub use mcs51_macros::task;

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
