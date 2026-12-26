use std::fmt;
use std::ops::RangeInclusive;
use std::time::Duration;

use crate::{Bus, Device, Image, cpu};

/// An 8051 with a device around it.
#[derive(Debug)]
pub struct Machine<D> {
    /// The memories.
    pub bus: Bus,
    /// The hardware around the processor.
    pub device: D,
    /// What kind of 8051 it is.
    pub config: Config,
    /// The address of the next instruction.
    pub pc: u16,
    /// The highest value of the stack pointer after a push or a call since the last reset.
    pub stack_peak: u8,
    pub(crate) cpu: cpu::State,
}

/// What differs between one 8051 and another. The default is an 8052 with 64 KiB of XDATA.
#[derive(Clone, Debug)]
pub struct Config {
    /// Bytes of internal RAM, 128 or 256.
    pub iram_size: usize,
    /// The XDATA that the chip has as plain memory. Registers in XDATA need no entry: a device answers for them.
    pub xdata: Vec<RangeInclusive<u16>>,
    /// The interrupts, the one served first among equals first.
    pub interrupts: Vec<Interrupt>,
    /// The frequency of the oscillator in hertz. It turns the time of the clock on the wall into clocks for
    /// [`Machine::run_for`] and [`Machine::run_until`].
    pub oscillator_hz: u32,
    /// Clocks of the oscillator in a machine cycle: 12 in the original, 1 in many newer chips.
    pub clocks_per_cycle: u32,
    /// The length of each instruction in machine cycles, by its first byte.
    pub cycles: [u8; 256],
}

/// One interrupt of the processor. `IE.7` enables them all together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interrupt {
    /// Its handler is at `8 * number + 3`.
    pub number: u8,
    /// Lets the interrupt through while it is 1.
    pub enable: Bit,
    /// High priority while it is 1. `None`: always low.
    pub priority: Option<Bit>,
}

/// One bit of a special function register.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bit {
    /// The address of the register.
    pub address: u8,
    /// 0 for the lowest bit.
    pub bit: u8,
}

/// Why a run cannot go on. `pc` is the address of the instruction that did it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[expect(missing_docs, reason = "the text above says what `pc` is, each variant what `address` is")]
pub enum Fault {
    /// No image put anything at the address of the instruction, or at one that it reads with `movc`.
    NoCode { pc: u16, address: u16 },
    /// The instruction uses XDATA where the chip has neither memory nor a device.
    NoXdata { pc: u16, address: u16 },
    /// The instruction uses internal RAM above [`Config::iram_size`], or the stack went past its end.
    NoIram { pc: u16, address: u16 },
    /// The opcode 0xA5, which the 8051 does not define.
    UndefinedInstruction { pc: u16 },
    /// A device called [`Bus::fail`].
    Device { pc: u16, message: String },
}

/// Program memory. It knows which bytes an image has set.
#[derive(Clone)]
pub struct Code {
    bytes: Vec<Option<u8>>,
}

impl<D: Device> Machine<D> {
    /// A machine without a program. RAM holds a fixed pattern that is not zero, as a chip promises nothing about RAM
    /// after power-on.
    pub fn new(config: Config, device: D) -> Self {
        let mut machine = Machine {
            bus: Bus {
                code: Code { bytes: Vec::new() },
                xdata: Box::new(std::array::from_fn(noise)),
                iram: std::array::from_fn(noise),
                sfr: Default::default(),
                clock: 0,
                pc: 0,
                failure: None,
            },
            device,
            config,
            pc: 0,
            stack_peak: 0,
            cpu: cpu::State::default(),
        };
        machine.reset();
        machine
    }

    /// Puts a program into program memory, on top of what is there.
    pub fn load(&mut self, image: &Image) {
        for (address, bytes) in &image.segments {
            self.bus.code.write(*address, bytes);
        }
    }

    /// Resets the processor and the device. RAM keeps its contents.
    pub fn reset(&mut self) {
        cpu::reset(self);
        self.device.reset(&mut self.bus);
    }

    /// Does one instruction, or enters an interrupt handler, or lets one machine cycle pass while the processor sleeps.
    pub fn step(&mut self) -> Result<(), Fault> {
        cpu::step(self)
    }

    /// Runs for at least `time` on the oscillator of [`Config::oscillator_hz`], to the end of an instruction.
    pub fn run_for(&mut self, time: Duration) -> Result<(), Fault> {
        self.run_until(time, |_| false).map(drop)
    }

    /// Runs until `done` returns true, which it is asked before each instruction, or until the time `limit` has passed.
    /// Returns whether `done` ended the run.
    pub fn run_until(&mut self, limit: Duration, mut done: impl FnMut(&Self) -> bool) -> Result<bool, Fault> {
        let end = self.bus.clock.saturating_add(self.config.clocks(limit));
        loop {
            if done(self) {
                return Ok(true);
            }
            if self.bus.clock >= end {
                return Ok(false);
            }
            self.step()?;
        }
    }

    /// Whether the program has come to its end: it jumps to itself or sleeps, and no enabled interrupt can change that.
    pub fn is_halted(&self) -> bool {
        cpu::is_halted(self)
    }
}

impl Default for Config {
    #[expect(clippy::single_range_in_vec_init, reason = "it is a list of ranges")]
    fn default() -> Self {
        let interrupt = |number| Interrupt {
            number,
            enable: Bit { address: 0xa8, bit: number },
            priority: Some(Bit { address: 0xb8, bit: number }),
        };
        Config {
            iram_size: 256,
            xdata: vec![0..=0xffff],
            interrupts: (0..6).map(interrupt).collect(),
            oscillator_hz: 12_000_000,
            clocks_per_cycle: 12,
            cycles: cpu::CYCLES,
        }
    }
}

impl Config {
    /// The clocks of the oscillator in `time`, rounded up. A number that does not fit is as good as endless.
    fn clocks(&self, time: Duration) -> u64 {
        let clocks = (time.as_nanos() * u128::from(self.oscillator_hz)).div_ceil(1_000_000_000);
        clocks.try_into().unwrap_or(u64::MAX)
    }
}

impl Code {
    /// The byte at `address`, if an image has set it.
    pub fn read(&self, address: usize) -> Option<u8> {
        *self.bytes.get(address)?
    }

    /// Sets the bytes from `address` on.
    pub fn write(&mut self, address: usize, bytes: &[u8]) {
        let end = address + bytes.len();
        if self.bytes.len() < end {
            self.bytes.resize(end, None);
        }
        for (place, byte) in self.bytes[address..end].iter_mut().zip(bytes) {
            *place = Some(*byte);
        }
    }
}

/// Only how much there is.
impl fmt::Debug for Code {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let set = self.bytes.iter().flatten().count();
        f.debug_struct("Code").field("bytes_set", &set).finish_non_exhaustive()
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Fault::NoCode { pc, address } => write!(f, "{pc:#06x}: there is no program at {address:#06x}"),
            Fault::NoXdata { pc, address } => write!(f, "{pc:#06x}: there is no XDATA at {address:#06x}"),
            Fault::NoIram { pc, address } => write!(f, "{pc:#06x}: there is no internal RAM at {address:#04x}"),
            Fault::UndefinedInstruction { pc } => write!(f, "{pc:#06x}: the instruction 0xa5 is not defined"),
            Fault::Device { pc, message } => write!(f, "{pc:#06x}: {message}"),
        }
    }
}

impl std::error::Error for Fault {}

/// A byte that depends on `address`, never zero.
fn noise(address: usize) -> u8 {
    (address as u32).wrapping_mul(0x9e37_79b1).to_le_bytes()[3] | 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_knows_what_an_image_has_set() {
        let mut machine = Machine::new(Config::default(), ());
        machine.load(&Image::from_binary(2, &[0x80, 0xfe]));
        let bytes: Vec<_> = (0..5).map(|address| machine.bus.code.read(address)).collect();
        assert_eq!(bytes, [None, None, Some(0x80), Some(0xfe), None]);
    }

    /// A machine at 0 in an endless `sjmp`, which takes two machine cycles.
    fn waiting(config: Config) -> Machine<()> {
        let mut machine = Machine::new(config, ());
        machine.load(&Image::from_binary(0, &[0x80, 0xfe]));
        machine
    }

    #[test]
    fn time_becomes_clocks_of_the_oscillator() {
        let after = |oscillator_hz, time| {
            let mut machine = waiting(Config { oscillator_hz, ..Config::default() });
            machine.run_for(time).unwrap();
            machine.bus.clock
        };
        assert_eq!(after(12_000_000, Duration::from_millis(1)), 12_000);
        assert_eq!(after(24_000_000, Duration::from_millis(1)), 24_000);
        // To the end of the instruction in which the time is over.
        assert_eq!(after(12_000_000, Duration::from_nanos(1)), 24);
        assert_eq!(after(11_059_200, Duration::from_millis(1)), 11_064);
        assert_eq!(after(12_000_000, Duration::ZERO), 0);
    }

    #[test]
    fn a_run_ends_when_the_caller_is_content_or_at_the_limit() {
        let mut machine = waiting(Config::default());
        assert_eq!(machine.run_until(Duration::MAX, |machine| machine.bus.clock >= 240), Ok(true));
        assert_eq!(machine.bus.clock, 240);
        assert_eq!(machine.run_until(Duration::from_micros(4), |_| false), Ok(false));
        assert_eq!(machine.bus.clock, 288);
        assert_eq!(machine.run_until(Duration::ZERO, |_| true), Ok(true));
        assert_eq!(machine.bus.clock, 288);
    }

    #[test]
    fn ram_is_never_zero_at_power_on() {
        let machine = Machine::new(Config::default(), ());
        assert!(machine.bus.xdata.iter().chain(&machine.bus.iram).all(|byte| *byte != 0));
    }
}
