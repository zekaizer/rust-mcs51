use super::falls;
use crate::{Bit, Bus, Device, pins, sfr};

/// The bit PD of PCON.
const POWER_DOWN: u8 = 0x02;

/// An interrupt that a pin requests, by its low level or by its falling edge.
///
/// [`ExternalInterrupt::int0`] and [`ExternalInterrupt::int1`] are those of the 8051. A chip with more of them uses this
/// type for each:
///
/// ```
/// use mcs51_emu::{Bit, Device, peripherals::{ExternalInterrupt, ExternalInterruptConfig}, sfr};
///
/// const XICON: u8 = 0xc0;
///
/// let int2 = ExternalInterrupt::new(ExternalInterruptConfig {
///     pin: Bit { address: sfr::P1, bit: 4 },
///     request: Bit { address: XICON, bit: 1 },
///     edge: Bit { address: XICON, bit: 0 },
///     interrupt: 6,
/// });
/// let all = (ExternalInterrupt::int0(), (ExternalInterrupt::int1(), int2));
/// ```
#[derive(Clone, Debug)]
pub struct ExternalInterrupt {
    config: ExternalInterruptConfig,
    /// The level of the pin when it was last sampled.
    sampled: bool,
}

/// Where an [`ExternalInterrupt`] is in the chip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExternalInterruptConfig {
    /// The pin that it watches.
    pub pin: Bit,
    /// The request, such as `IE0`. Hardware sets it, and clears it on entry of the handler if the edge caused it.
    pub request: Bit,
    /// What makes a request, such as `IT0`: 1 for the falling edge, 0 for the low level.
    pub edge: Bit,
    /// The number of the interrupt.
    pub interrupt: u8,
}

impl ExternalInterrupt {
    /// An interrupt at another place than those of the 8051.
    pub fn new(config: ExternalInterruptConfig) -> Self {
        ExternalInterrupt { config, sampled: false }
    }

    /// INT0 of the 8051: P3.2, with its bits in `TCON`.
    pub fn int0() -> Self {
        Self::new(ExternalInterruptConfig {
            pin: pins::INT0,
            request: Bit { address: sfr::TCON, bit: 1 },
            edge: Bit { address: sfr::TCON, bit: 0 },
            interrupt: 0,
        })
    }

    /// INT1 of the 8051: P3.3, with its bits in `TCON`.
    pub fn int1() -> Self {
        Self::new(ExternalInterruptConfig {
            pin: pins::INT1,
            request: Bit { address: sfr::TCON, bit: 3 },
            edge: Bit { address: sfr::TCON, bit: 2 },
            interrupt: 2,
        })
    }
}

impl Device for ExternalInterrupt {
    fn reset(&mut self, _: &mut Bus) {
        self.sampled = false;
    }

    fn advance(&mut self, _: u32, bus: &mut Bus) {
        let level = bus.pins.level(self.config.pin);
        let falls = falls(&mut self.sampled, level);
        if !bus.sfr.bit(self.config.edge) {
            bus.sfr.set_bit(self.config.request, !level);
        } else if falls {
            bus.sfr.set_bit(self.config.request, true);
        }
    }

    fn interrupts(&self, bus: &Bus) -> u32 {
        let power_down = bus.sfr[sfr::PCON] & POWER_DOWN != 0;
        let low_level = !bus.sfr.bit(self.config.edge) && !bus.pins.level(self.config.pin);
        u32::from(bus.sfr.bit(self.config.request) || power_down && low_level) << self.config.interrupt
    }

    fn enter_interrupt(&mut self, number: u8, bus: &mut Bus) {
        if number == self.config.interrupt && bus.sfr.bit(self.config.edge) {
            bus.sfr.set_bit(self.config.request, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::peripherals::Bench;
    use crate::{Config, Machine};

    /// Each of the two with its number, its pin, and the masks of its request and edge bits in TCON.
    fn both() -> [(Machine<ExternalInterrupt>, u8, Bit, u8, u8); 2] {
        let machine = |device| Machine::new(Config::default(), device);
        [
            (machine(ExternalInterrupt::int0()), 0, pins::INT0, 0x02, 0x01),
            (machine(ExternalInterrupt::int1()), 2, pins::INT1, 0x08, 0x04),
        ]
    }

    #[test]
    fn a_low_level_requests_as_long_as_it_lasts() {
        for (mut machine, number, pin, request, _) in both() {
            machine.bus.pins.drive(pin, false);
            assert_eq!(machine.requests(), 0, "not sampled yet");
            machine.pass_cycles(1);
            assert_eq!((machine.requests(), machine.program_reads(sfr::TCON)), (1 << number, request));
            machine.enter_handler(number);
            assert_eq!(machine.requests(), 1 << number);
            machine.bus.pins.drive(pin, true);
            machine.pass_cycles(1);
            assert_eq!(machine.requests(), 0);
        }
    }

    #[test]
    fn a_falling_edge_requests_once() {
        for (mut machine, number, pin, request, edge) in both() {
            machine.program_writes(sfr::TCON, edge);
            machine.pass_cycles(1);
            assert_eq!(machine.requests(), 0);
            machine.bus.pins.drive(pin, false);
            machine.pass_cycles(1);
            assert_eq!((machine.requests(), machine.program_reads(sfr::TCON)), (1 << number, edge | request));
            machine.bus.pins.drive(pin, true);
            machine.pass_cycles(1);
            assert_eq!(machine.requests(), 1 << number, "the request outlasts the pulse");
            machine.enter_handler(number);
            assert_eq!((machine.requests(), machine.program_reads(sfr::TCON)), (0, edge));
            machine.bus.pins.drive(pin, false);
            machine.pass_cycles(1);
            machine.enter_handler(number);
            machine.pass_cycles(5);
            assert_eq!(machine.requests(), 0, "a level is no edge");
        }
    }

    #[test]
    fn the_program_can_pull_the_pin_low_itself() {
        for (mut machine, number, pin, _, edge) in both() {
            machine.program_writes(sfr::TCON, edge);
            machine.pass_cycles(1);
            machine.bus.pins.set_latch(pin.address, !(1 << pin.bit));
            machine.pass_cycles(1);
            assert_eq!(machine.requests(), 1 << number);
        }
    }

    #[test]
    fn entering_another_handler_leaves_the_request() {
        for (mut machine, number, pin, _, edge) in both() {
            machine.program_writes(sfr::TCON, edge);
            machine.pass_cycles(1);
            machine.bus.pins.drive(pin, false);
            machine.pass_cycles(1);
            machine.enter_handler(2 - number);
            assert_eq!(machine.requests(), 1 << number);
        }
    }

    /// Nothing samples the pin in power-down, but a low level gets through.
    #[test]
    fn a_low_level_ends_power_down() {
        for (mut machine, number, pin, _, edge) in both() {
            machine.program_writes(sfr::PCON, 0x02);
            assert_eq!(machine.requests(), 0);
            machine.bus.pins.drive(pin, false);
            assert_eq!(machine.requests(), 1 << number);
            machine.program_writes(sfr::TCON, edge);
            assert_eq!(machine.requests(), 0);
        }
    }
}
