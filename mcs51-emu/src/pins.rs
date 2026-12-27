//! The pins of the ports, and the names of those that have a second use in the 8052.
//!
//! A pin has the address of its port and the number of its bit, as in the name `P3.2`.

use crate::{Bit, sfr};

macro_rules! pins {
    ($($name:ident = $port:ident . $bit:literal, $text:literal;)*) => {
        $(#[doc = $text] pub const $name: Bit = Bit { address: sfr::$port, bit: $bit };)*
    };
}

pins! {
    T2 = P1.0, "Input of timer 2 as a counter.";
    T2EX = P1.1, "Reloads or captures timer 2.";
    RXD = P3.0, "Input of the serial port.";
    TXD = P3.1, "Output of the serial port.";
    INT0 = P3.2, "External interrupt 0, and the gate of timer 0.";
    INT1 = P3.3, "External interrupt 1, and the gate of timer 1.";
    T0 = P3.4, "Input of timer 0 as a counter.";
    T1 = P3.5, "Input of timer 1 as a counter.";
}

/// The levels of all pins. A pin is low if the chip or the world outside pulls it low, and high otherwise.
///
/// ```
/// use mcs51_emu::{Config, Machine, pins, sfr};
///
/// let mut machine = Machine::new(Config::default(), ());
/// machine.bus.pins.drive(pins::INT0, false);
/// assert!(!machine.bus.pins.level(pins::INT0));
/// assert_eq!(machine.bus.pins.levels(sfr::P3), 0b1111_1011);
/// ```
///
/// # Panics
///
/// Every method panics if the address of the port is below 0x80.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pins {
    latches: sfr::Registers,
    outside: sfr::Registers,
}

impl Default for Pins {
    /// Nobody pulls a pin low.
    fn default() -> Self {
        Pins { latches: sfr::Registers::filled(0xff), outside: sfr::Registers::filled(0xff) }
    }
}

impl Pins {
    /// The level of one pin.
    pub fn level(&self, pin: Bit) -> bool {
        self.latches.bit(pin) && self.outside.bit(pin)
    }

    /// The levels of the eight pins of `port`.
    pub fn levels(&self, port: u8) -> u8 {
        self.latches[port] & self.outside[port]
    }

    /// Sets the side of the world outside: `false` pulls the pin low, `true` lets it go. The chip looks at its pins once
    /// in each [`advance`](crate::Device::advance) and does not see a pulse between two of them.
    pub fn drive(&mut self, pin: Bit, level: bool) {
        self.outside.set_bit(pin, level);
    }

    /// The side of the chip: what the program put out last on `port`.
    pub fn latch(&self, port: u8) -> u8 {
        self.latches[port]
    }

    /// Sets the side of the chip. For the device that has the register of the port.
    pub fn set_latch(&mut self, port: u8, value: u8) {
        self.latches[port] = value;
    }
}
