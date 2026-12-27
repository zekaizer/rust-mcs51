//! The special function registers of the 8052, by address, and the memory behind them.
//!
//! A chip has registers of its own at the addresses that are not here. Its model names them itself.

use std::ops::{Index, IndexMut};

use crate::Bit;

macro_rules! addresses {
    ($($name:ident = $address:literal, $text:literal;)*) => { $(#[doc = $text] pub const $name: u8 = $address;)* };
}

addresses! {
    P0 = 0x80, "Port 0.";
    SP = 0x81, "Stack pointer.";
    DPL = 0x82, "Data pointer, low byte.";
    DPH = 0x83, "Data pointer, high byte.";
    PCON = 0x87, "Power control.";
    TCON = 0x88, "Control of timers 0 and 1 and of the external interrupts.";
    TMOD = 0x89, "Modes of timers 0 and 1.";
    TL0 = 0x8a, "Timer 0, low byte.";
    TL1 = 0x8b, "Timer 1, low byte.";
    TH0 = 0x8c, "Timer 0, high byte.";
    TH1 = 0x8d, "Timer 1, high byte.";
    P1 = 0x90, "Port 1.";
    SCON = 0x98, "Control of the serial port.";
    SBUF = 0x99, "Data of the serial port.";
    P2 = 0xa0, "Port 2.";
    IE = 0xa8, "Interrupt enable.";
    P3 = 0xb0, "Port 3.";
    IP = 0xb8, "Interrupt priority.";
    T2CON = 0xc8, "Control of timer 2.";
    RCAP2L = 0xca, "Capture and reload of timer 2, low byte.";
    RCAP2H = 0xcb, "Capture and reload of timer 2, high byte.";
    TL2 = 0xcc, "Timer 2, low byte.";
    TH2 = 0xcd, "Timer 2, high byte.";
    PSW = 0xd0, "Program status word.";
    ACC = 0xe0, "Accumulator.";
    B = 0xf0, "Register for `mul` and `div`.";
}

/// The 128 special function registers. An index is the address of a register, so it is 0x80 or more:
///
/// ```
/// use mcs51_emu::{Config, Machine, sfr};
///
/// let mut machine = Machine::new(Config::default(), ());
/// machine.bus.sfr[sfr::DPH] = 0x12;
/// assert_eq!(machine.bus.sfr[0x83], 0x12);
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Registers([u8; 0x80]);

impl Default for Registers {
    fn default() -> Self {
        Registers::filled(0)
    }
}

impl Registers {
    pub(crate) fn filled(value: u8) -> Self {
        Registers([value; 0x80])
    }

    /// Whether one bit is set.
    ///
    /// # Panics
    ///
    /// If the address of the bit is below 0x80.
    pub fn bit(&self, bit: Bit) -> bool {
        self[bit.address] >> bit.bit & 1 != 0
    }

    /// Changes one bit.
    ///
    /// # Panics
    ///
    /// If the address of the bit is below 0x80.
    pub fn set_bit(&mut self, bit: Bit, value: bool) {
        self[bit.address] = self[bit.address] & !(1 << bit.bit) | u8::from(value) << bit.bit;
    }
}

impl Index<u8> for Registers {
    type Output = u8;

    /// # Panics
    ///
    /// If `address` is below 0x80.
    fn index(&self, address: u8) -> &u8 {
        &self.0[place(address)]
    }
}

impl IndexMut<u8> for Registers {
    /// # Panics
    ///
    /// If `address` is below 0x80.
    fn index_mut(&mut self, address: u8) -> &mut u8 {
        &mut self.0[place(address)]
    }
}

fn place(address: u8) -> usize {
    usize::from(address.checked_sub(0x80).expect("a special function register is at 0x80 or above"))
}
