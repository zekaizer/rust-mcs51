//! An 8051 on the computer, for tests of firmware without the chip.
//!
//! [`Machine`] is the processor with its memories. Everything a chip adds to them is a [`Device`]: Rust code that
//! answers when the program reads or writes a register, lets time pass and asks for interrupts. The timers, the serial
//! port and the ports of the 8052 are devices like any other, in [`peripherals`]. The model of a chip belongs to the
//! project that has the firmware, not here.
//!
//! The machine is stricter than a chip. What a program can only do by mistake, such as executing memory that holds no
//! code or using XDATA that the chip does not have, ends the run with a [`Fault`].
//!
//! The library knows nothing of the compiler: it runs an [`Image`] of any toolchain for the 8051.

#![forbid(unsafe_code)]
#![warn(missing_docs, missing_debug_implementations)]

mod cpu;
mod device;
pub mod image;
mod machine;
pub mod peripherals;
pub mod pins;
mod recorder;
mod registers;
pub mod sfr;

pub use device::{Bus, Device};
pub use image::Image;
pub use machine::{Bit, Config, Fault, Interrupt, Machine, Ranges};
pub use recorder::{Access, Address, Effect, Recorder};
pub use registers::Registers;
