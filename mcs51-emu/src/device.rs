use std::fmt;

use crate::machine::Code;
use crate::pins::Pins;
use crate::sfr;

/// What a device can reach besides itself.
#[derive(Clone)]
pub struct Bus {
    /// Program memory, by the address that [`Device::code_address`] returns.
    pub code: Code,
    /// XDATA, all 64 KiB of it. [`Config::xdata`](crate::Config::xdata) says which part a program may use; a device may
    /// use all.
    pub xdata: Box<[u8; 0x1_0000]>,
    /// Internal RAM. The upper half is what indirect addresses reach.
    pub iram: [u8; 0x100],
    /// The special function registers by address: those of the processor, those that no device answers for, and those that
    /// a device keeps here to let other devices see them.
    pub sfr: sfr::Registers,
    /// Clocks of the oscillator since the last reset, up to the end of the current instruction. It counts on
    /// in power-down, for the world outside.
    pub clock: u64,
    /// The address of the current instruction.
    pub pc: u16,
    /// The pins of the ports, where the chip and the world outside meet.
    pub pins: Pins,
    /// How often each timer has overflowed in the current [`Device::advance`], by its number. Each timer writes its own
    /// entry and the serial ports take their baud rates from there, so a timer comes before them in a chip.
    pub overflows: [u32; 8],
    /// The message of the first call of [`Bus::fail`].
    pub(crate) failure: Option<String>,
}

impl Bus {
    /// Ends the run with [`Fault::Device`](crate::Fault::Device) after the current instruction. For a model that sees the
    /// program do what the chip does not allow. The first message counts.
    pub fn fail(&mut self, message: impl Into<String>) {
        self.failure.get_or_insert_with(|| message.into());
    }
}

/// Without the memories, which would fill the screen.
impl fmt::Debug for Bus {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let Bus { sfr, clock, pc, failure, .. } = self;
        f.debug_struct("Bus")
            .field("pc", &format_args!("{pc:#06x}"))
            .field("clock", clock)
            .field("sfr", &format_args!("{sfr:02x?}"))
            .field("failure", failure)
            .finish_non_exhaustive()
    }
}

/// Hardware around the processor.
///
/// An instruction first takes its time and then does its work: [`advance`](Device::advance) comes before the reads and
/// writes of the same instruction. What it writes thus counts from its end, as on the chip, and [`Bus::clock`] is the
/// time of the access.
///
/// Every method has a default that does nothing. `None` and `false` mean that the address is not one of this device;
/// the access then goes to the next device and in the end to the plain memory in [`Bus`].
///
/// A pair of devices is a device: the first one is asked first. A chip with many parts is best a struct with a field for
/// each part, so that a test can look at them by name. `&mut D` and `Box<dyn Device>` are devices as well.
#[allow(unused_variables)]
pub trait Device {
    /// The processor and its registers have just been reset.
    fn reset(&mut self, bus: &mut Bus) {}

    /// The program reads XDATA, with `movx`.
    fn read_xdata(&mut self, address: u16, bus: &mut Bus) -> Option<u8> {
        None
    }

    /// The program writes XDATA, with `movx`. `true` if the write is done.
    fn write_xdata(&mut self, address: u16, value: u8, bus: &mut Bus) -> bool {
        false
    }

    /// The program reads a special function register. The registers of the processor itself (`ACC`, `B`, `PSW`, `SP`,
    /// `DPL` and `DPH`) never come here.
    ///
    /// `latch` is true for the read of an instruction that writes the register back, such as `inc` or `setb`, and for P2
    /// as the high byte of a `movx` by R0 or R1. A port then gives the value written last and not the state of its pins.
    fn read_sfr(&mut self, address: u8, latch: bool, bus: &mut Bus) -> Option<u8> {
        None
    }

    /// The program writes a special function register, as a whole even if the instruction names one bit. `true` if the
    /// write is done; otherwise the value goes to [`Bus::sfr`]. Not for the registers of the processor itself.
    fn write_sfr(&mut self, address: u8, value: u8, bus: &mut Bus) -> bool {
        false
    }

    /// Time passes: the length of the next instruction, or a machine cycle while the processor is idle. [`Bus::clock`]
    /// is already at the end of it. Not called in power-down, where the oscillator stands still.
    fn advance(&mut self, clocks: u32, bus: &mut Bus) {}

    /// The interrupts this device asks for, as a mask of their numbers. Asked after each instruction and in power-down.
    /// Whether they are enabled is the business of the processor. Whatever is asked for in power-down wakes the
    /// processor, so a device whose interrupt cannot do that does not ask while PCON has the bit.
    fn interrupts(&self, bus: &Bus) -> u32 {
        0
    }

    /// The processor enters the handler of interrupt `number`. Here a device drops the requests that hardware drops.
    fn enter_interrupt(&mut self, number: u8, bus: &mut Bus) {}

    /// Where in [`Bus::code`] the processor finds the program address `address`. For chips with code banks. The first
    /// device that returns something decides.
    fn code_address(&self, address: u16, bus: &Bus) -> Option<usize> {
        None
    }
}

/// No hardware at all.
impl Device for () {}

/// Passes every call on to `**self`.
macro_rules! forward {
    ($($owner:ty),*) => { $(
        impl<D: Device + ?Sized> Device for $owner {
            fn reset(&mut self, bus: &mut Bus) {
                (**self).reset(bus);
            }

            fn read_xdata(&mut self, address: u16, bus: &mut Bus) -> Option<u8> {
                (**self).read_xdata(address, bus)
            }

            fn write_xdata(&mut self, address: u16, value: u8, bus: &mut Bus) -> bool {
                (**self).write_xdata(address, value, bus)
            }

            fn read_sfr(&mut self, address: u8, latch: bool, bus: &mut Bus) -> Option<u8> {
                (**self).read_sfr(address, latch, bus)
            }

            fn write_sfr(&mut self, address: u8, value: u8, bus: &mut Bus) -> bool {
                (**self).write_sfr(address, value, bus)
            }

            fn advance(&mut self, clocks: u32, bus: &mut Bus) {
                (**self).advance(clocks, bus);
            }

            fn interrupts(&self, bus: &Bus) -> u32 {
                (**self).interrupts(bus)
            }

            fn enter_interrupt(&mut self, number: u8, bus: &mut Bus) {
                (**self).enter_interrupt(number, bus);
            }

            fn code_address(&self, address: u16, bus: &Bus) -> Option<usize> {
                (**self).code_address(address, bus)
            }
        }
    )* };
}

forward!(&mut D, Box<D>);

impl<A: Device, B: Device> Device for (A, B) {
    fn reset(&mut self, bus: &mut Bus) {
        self.0.reset(bus);
        self.1.reset(bus);
    }

    fn read_xdata(&mut self, address: u16, bus: &mut Bus) -> Option<u8> {
        self.0.read_xdata(address, bus).or_else(|| self.1.read_xdata(address, bus))
    }

    fn write_xdata(&mut self, address: u16, value: u8, bus: &mut Bus) -> bool {
        self.0.write_xdata(address, value, bus) || self.1.write_xdata(address, value, bus)
    }

    fn read_sfr(&mut self, address: u8, latch: bool, bus: &mut Bus) -> Option<u8> {
        self.0.read_sfr(address, latch, bus).or_else(|| self.1.read_sfr(address, latch, bus))
    }

    fn write_sfr(&mut self, address: u8, value: u8, bus: &mut Bus) -> bool {
        self.0.write_sfr(address, value, bus) || self.1.write_sfr(address, value, bus)
    }

    fn advance(&mut self, clocks: u32, bus: &mut Bus) {
        self.0.advance(clocks, bus);
        self.1.advance(clocks, bus);
    }

    fn interrupts(&self, bus: &Bus) -> u32 {
        self.0.interrupts(bus) | self.1.interrupts(bus)
    }

    fn enter_interrupt(&mut self, number: u8, bus: &mut Bus) {
        self.0.enter_interrupt(number, bus);
        self.1.enter_interrupt(number, bus);
    }

    fn code_address(&self, address: u16, bus: &Bus) -> Option<usize> {
        self.0.code_address(address, bus).or_else(|| self.1.code_address(address, bus))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Config, Machine};

    /// Answers at one address of XDATA and asks for one interrupt.
    struct Register(u16, u8);

    impl Device for Register {
        fn read_xdata(&mut self, address: u16, _: &mut Bus) -> Option<u8> {
            (address == self.0).then_some(self.1)
        }

        fn write_xdata(&mut self, address: u16, value: u8, _: &mut Bus) -> bool {
            if address == self.0 {
                self.1 = value;
            }
            address == self.0
        }

        fn interrupts(&self, _: &Bus) -> u32 {
            1 << self.1
        }
    }

    #[test]
    fn the_first_device_that_knows_an_address_gets_the_access() {
        let mut machine = Machine::new(Config::default(), ((Register(8, 1), Register(9, 2)), Register(8, 3)));
        let Machine { device, bus, .. } = &mut machine;
        assert_eq!([8, 9, 10].map(|address| device.read_xdata(address, bus)), [Some(1), Some(2), None]);
        assert_eq!([8, 9, 10].map(|address| device.write_xdata(address, 5, bus)), [true, true, false]);
        assert_eq!((device.0.0.1, device.0.1.1, device.1.1), (5, 5, 3));
        assert_eq!(device.interrupts(bus), 1 << 5 | 1 << 3);
    }

    #[test]
    fn a_device_works_borrowed_and_boxed() {
        let mut register = Register(8, 1);
        let mut machine = Machine::new(Config::default(), &mut register);
        assert!(machine.device.write_xdata(8, 7, &mut machine.bus));
        assert_eq!(register.1, 7);
        let boxed: Box<dyn Device> = Box::new(register);
        let mut machine = Machine::new(Config::default(), boxed);
        assert_eq!(machine.device.read_xdata(8, &mut machine.bus), Some(7));
    }

    #[test]
    fn the_first_failure_counts() {
        let mut machine = Machine::new(Config::default(), ());
        machine.bus.fail("first");
        machine.bus.fail("second");
        assert_eq!(machine.bus.failure.as_deref(), Some("first"));
    }
}
