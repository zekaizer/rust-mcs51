use super::check;
use crate::{Bus, Device, sfr};

/// Ports: registers that put their bits out on pins and read the levels there. The pins are in [`Bus::pins`].
///
/// The default has the ports P0 to P3 of the 8051. A chip with more names them all:
///
/// ```
/// use mcs51_emu::{Bit, Config, Image, Machine, peripherals::Ports, sfr};
///
/// const P4: u8 = 0xc0;
///
/// let mut machine = Machine::new(Config::default(), Ports::new([sfr::P1, P4]));
/// machine.load(&Image::from_binary(0, &[
///     0x85, 0xc0, 0x90, // mov P1, P4
/// ]));
/// machine.bus.pins.drive(Bit { address: P4, bit: 0 }, false);
/// machine.step()?;
/// assert_eq!(machine.bus.pins.levels(sfr::P1), 0xfe);
/// # Ok::<(), mcs51_emu::Fault>(())
/// ```
#[derive(Clone, Debug)]
pub struct Ports {
    addresses: Vec<u8>,
}

impl Ports {
    /// Ports with their registers at `addresses`.
    ///
    /// # Panics
    ///
    /// If an address is below 0x80.
    pub fn new(addresses: impl Into<Vec<u8>>) -> Self {
        let addresses = addresses.into();
        check(&addresses, &[], &[], &[]);
        Ports { addresses }
    }
}

impl Default for Ports {
    fn default() -> Self {
        Ports::new([sfr::P0, sfr::P1, sfr::P2, sfr::P3])
    }
}

impl Device for Ports {
    fn reset(&mut self, bus: &mut Bus) {
        for &address in &self.addresses {
            bus.sfr[address] = 0xff;
            bus.pins.set_latch(address, 0xff);
        }
    }

    fn read_sfr(&mut self, address: u8, latch: bool, bus: &mut Bus) -> Option<u8> {
        let value = if latch { bus.pins.latch(address) } else { bus.pins.levels(address) };
        self.addresses.contains(&address).then_some(value)
    }

    fn write_sfr(&mut self, address: u8, value: u8, bus: &mut Bus) -> bool {
        let owned = self.addresses.contains(&address);
        if owned {
            bus.pins.set_latch(address, value);
            bus.sfr[address] = value;
        }
        owned
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::peripherals::Bench;
    use crate::{Bit, Config, Machine};

    #[test]
    fn a_pin_is_low_if_either_side_pulls_it_low() {
        let mut machine = Machine::new(Config::default(), Ports::default());
        for port in [sfr::P0, sfr::P1, sfr::P2, sfr::P3] {
            assert_eq!(machine.program_reads(port), 0xff);
            machine.program_writes(port, 0b1100);
            machine.bus.pins.drive(Bit { address: port, bit: 2 }, false);
            assert_eq!(machine.program_reads(port), 0b1000);
            assert_eq!((machine.bus.pins.levels(port), machine.bus.pins.latch(port)), (0b1000, 0b1100));
            machine.bus.pins.drive(Bit { address: port, bit: 2 }, true);
            assert_eq!(machine.program_reads(port), 0b1100);
        }
    }

    #[test]
    fn an_instruction_that_writes_a_port_back_reads_the_latch() {
        let mut machine = Machine::new(Config::default(), Ports::default());
        machine.program_writes(sfr::P1, 0xf0);
        machine.bus.pins.drive(Bit { address: sfr::P1, bit: 7 }, false);
        let value = machine.device.read_sfr(sfr::P1, true, &mut machine.bus);
        assert_eq!(value, Some(0xf0));
    }

    #[test]
    fn a_reset_changes_only_the_side_of_the_chip() {
        let mut machine = Machine::new(Config::default(), Ports::default());
        machine.program_writes(sfr::P2, 0);
        machine.bus.pins.drive(Bit { address: sfr::P2, bit: 0 }, false);
        machine.reset();
        assert_eq!((machine.bus.pins.latch(sfr::P2), machine.program_reads(sfr::P2)), (0xff, 0xfe));
        assert_eq!(machine.bus.sfr[sfr::P2], 0xff);
    }

    #[test]
    fn the_latch_is_among_the_registers() {
        let mut machine = Machine::new(Config::default(), Ports::default());
        machine.program_writes(sfr::P2, 0x12);
        assert_eq!(machine.bus.sfr[sfr::P2], 0x12);
    }

    #[test]
    fn an_address_without_a_port_is_left_to_others() {
        let mut machine = Machine::new(Config::default(), Ports::new([0xc0]));
        assert_eq!(machine.device.read_sfr(sfr::P1, false, &mut machine.bus), None);
        machine.program_writes(0xc0, 0x0f);
        machine.program_writes(sfr::P1, 0x0f);
        assert_eq!((machine.bus.pins.levels(0xc0), machine.bus.pins.levels(sfr::P1)), (0x0f, 0xff));
    }
}
