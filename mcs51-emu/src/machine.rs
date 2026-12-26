use std::fmt;
use std::ops::RangeInclusive;
use std::time::Duration;

use crate::{Bus, Device, Image, cpu};

/// An 8051 with a device around it.
///
/// A test of a firmware loads the program, lets it run for a time and looks at the device or at the memories. Here the
/// program switches a fan on at 30 degrees or more, and the thermometer is the model of a chip:
///
/// ```
/// use std::time::Duration;
///
/// use mcs51_emu::{Bus, Config, Device, Fault, Image, Machine, sfr};
///
/// /// Shows its temperature at address 0x8000 of XDATA.
/// struct Thermometer {
///     celsius: u8,
/// }
///
/// impl Device for Thermometer {
///     fn read_xdata(&mut self, address: u16, _: &mut Bus) -> Option<u8> {
///         (address == 0x8000).then_some(self.celsius)
///     }
/// }
///
/// fn main() -> Result<(), Fault> {
///     let program = Image::from_binary(0, &[
///         0x90, 0x80, 0x00, //       mov  dptr,#0x8000
///         0xe0, //             loop: movx a,@dptr
///         0xc3, //                   clr  c
///         0x94, 30, //               subb a,#30
///         0xb3, //                   cpl  c
///         0x92, 0x90, //             mov  p1.0,c
///         0x80, 0xf7, //             sjmp loop
///     ]);
///     let mut machine = Machine::new(Config::default(), Thermometer { celsius: 20 });
///     machine.load(&program);
///
///     machine.run_for(Duration::from_millis(1))?;
///     assert_eq!(machine.bus.sfr[sfr::P1] & 1, 0);
///
///     machine.device.celsius = 35;
///     machine.run_for(Duration::from_millis(1))?;
///     assert_eq!(machine.bus.sfr[sfr::P1] & 1, 1);
///     Ok(())
/// }
/// ```
#[derive(Clone, Debug)]
pub struct Machine<D> {
    /// The memories.
    pub bus: Bus,
    /// The hardware around the processor.
    pub device: D,
    /// What kind of 8051 it is.
    pub config: Config,
    /// The address of the next instruction.
    pub pc: u16,
    /// The highest value of the stack pointer after a push, a call or the entry of an interrupt since the last reset. 0
    /// if there was none.
    pub stack_peak: u8,
    pub(crate) cpu: cpu::State,
}

/// What differs between one 8051 and another. The default is an 8052 with 64 KiB of XDATA at 12 MHz.
///
/// A chip names what is different. This one has 128 bytes of RAM, 1 KiB of XDATA, a machine cycle of one clock and an
/// interrupt more:
///
/// ```
/// use mcs51_emu::{Bit, Config, Interrupt, Machine};
///
/// let mut config = Config {
///     iram_size: 128,
///     xdata: (0x0000..=0x03ff).into(),
///     oscillator_hz: 24_000_000,
///     clocks_per_cycle: 1,
///     ..Config::default()
/// };
/// config.interrupts.push(Interrupt { number: 8, enable: Bit { address: 0xe8, bit: 0 }, priority: None });
/// config.cycles[0xa4] = 5; // mul
/// let machine = Machine::new(config, ());
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// Bytes of internal RAM, 128 or 256.
    pub iram_size: usize,
    /// The XDATA that the chip has as plain memory. Registers in XDATA need no entry: a device answers for them.
    pub xdata: Ranges,
    /// The interrupts, the one served first among equals first. Their bits, like PCON, count as [`Bus::sfr`] holds them:
    /// a device that answers for such a register has to keep the value there.
    ///
    /// After `reti`, and after an instruction that reads or writes IE or another register with a bit of this list, one
    /// more instruction runs before any interrupt.
    pub interrupts: Vec<Interrupt>,
    /// The frequency of the oscillator in hertz. It turns the time of the clock on the wall into clocks for
    /// [`Machine::run_for`] and [`Machine::run_until`].
    pub oscillator_hz: u32,
    /// Clocks of the oscillator in a machine cycle: 12 in the original, 1 in many newer chips.
    ///
    /// This is the speed of the processor alone. The timers and the serial port count the clocks by themselves and stay
    /// as fast as in the original, as they do in many chips with a faster processor. Where they do not, their
    /// configuration says so: see [Clocks](crate::peripherals#clocks), with a whole chip as an example.
    pub clocks_per_cycle: u32,
    /// The length of each instruction in machine cycles, by its first byte. The default is that of the original.
    ///
    /// For a chip that takes other times, put the numbers of its manual here, and with them the `clocks_per_cycle` that
    /// they count. The table has one number for each opcode. Where a chip takes longer for a jump that it does than for
    /// one that it does not, or for a slow address, choose the number that the test needs: the time of the emulator is
    /// then only near that of the chip.
    pub cycles: [u8; 256],
    /// The length of the entry of an interrupt in machine cycles, from the end of the last instruction to the start of the
    /// handler: 2 in the original.
    pub interrupt_cycles: u8,
}

/// The addresses that a chip has in one of its memories: one range, several, or none.
///
/// ```
/// use mcs51_emu::Ranges;
///
/// let small = Ranges::from(0x0000..=0x03ff);
/// assert!(small.contains(0x03ff) && !small.contains(0x0400));
///
/// let with_a_gap = Ranges::from([0x0000..=0x7fff, 0x9000..=0xffff]);
/// assert!(with_a_gap.contains(0x9000) && !with_a_gap.contains(0x8000));
///
/// assert!(!Ranges::default().contains(0));
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ranges(Vec<RangeInclusive<u16>>);

impl Ranges {
    /// Whether `address` is in one of the ranges.
    pub fn contains(&self, address: u16) -> bool {
        self.0.iter().any(|range| range.contains(&address))
    }
}

impl From<RangeInclusive<u16>> for Ranges {
    fn from(range: RangeInclusive<u16>) -> Self {
        Ranges(vec![range])
    }
}

impl<const N: usize> From<[RangeInclusive<u16>; N]> for Ranges {
    fn from(ranges: [RangeInclusive<u16>; N]) -> Self {
        Ranges(ranges.into())
    }
}

impl FromIterator<RangeInclusive<u16>> for Ranges {
    fn from_iter<I: IntoIterator<Item = RangeInclusive<u16>>>(ranges: I) -> Self {
        Ranges(ranges.into_iter().collect())
    }
}

/// One interrupt of the processor. `IE.7` enables them all together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Interrupt {
    /// Its handler is at `8 * number + 3`. At most 31, as [`Device::interrupts`] has 32 bits.
    pub number: u8,
    /// Lets the interrupt through while it is 1.
    pub enable: Bit,
    /// High priority while it is 1. `None`: always low.
    pub priority: Option<Bit>,
}

/// One bit of a special function register.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Bit {
    /// The address of the register, 0x80 or more.
    pub address: u8,
    /// 0 for the lowest bit, 7 for the highest.
    pub bit: u8,
}

/// Why a run cannot go on. `pc` is the address of the instruction that did it, or the one that an interrupt came before.
///
/// The instruction has then changed nothing in the processor and its memories, and [`Machine::pc`] still points to it, so
/// that a look at the machine shows what led to the fault. Only its time has passed. A [`Fault::Device`] comes after the
/// instruction is done.
///
/// ```
/// use mcs51_emu::{Config, Fault, Image, Machine, sfr};
///
/// let mut machine = Machine::new(Config { iram_size: 128, ..Config::default() }, ());
/// machine.load(&Image::from_binary(0, &[0x78, 0x90, 0x76, 0x01])); // mov r0,#0x90; mov @r0,#1
/// machine.step()?;
/// let fault = machine.step().unwrap_err();
/// assert_eq!(fault, Fault::NoIram { pc: 2, address: 0x90 });
/// assert_eq!(fault.to_string(), "0x0002: there is no internal RAM at 0x90");
/// assert_eq!((fault.pc(), machine.registers().r[0]), (2, 0x90));
/// # Ok::<(), Fault>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[expect(missing_docs, reason = "the text above says what `pc` is, each variant what `address` is")]
pub enum Fault {
    /// No image put anything at the address of the instruction, or at one that it reads with `movc`.
    NoCode { pc: u16, address: u16 },
    /// The instruction uses XDATA where the chip has neither memory nor a device.
    NoXdata { pc: u16, address: u16 },
    /// The instruction uses internal RAM above [`Config::iram_size`], or the stack went past its end. A stack that grows
    /// over the end of 256 bytes, where a chip goes on at 0, has the address 0x100.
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
    ///
    /// # Panics
    ///
    /// If `config` has more than 256 bytes of internal RAM, an oscillator of 0 Hz, an instruction that takes no time,
    /// an interrupt above 31 or a [`Bit`] that is none.
    pub fn new(config: Config, device: D) -> Self {
        assert!(config.iram_size <= 256, "an 8051 has at most 256 bytes of internal RAM");
        assert!(config.oscillator_hz > 0, "an oscillator of 0 Hz gives no time");
        let lengths = config.cycles.iter().map(|cycles| u32::from(*cycles) * config.clocks_per_cycle);
        assert!(lengths.min() > Some(0), "an instruction that takes no time never ends a run");
        for interrupt in &config.interrupts {
            assert!(interrupt.number < 32, "the interrupt {} is above 31", interrupt.number);
            for bit in [Some(interrupt.enable), interrupt.priority].into_iter().flatten() {
                assert!(bit.address >= 0x80 && bit.bit < 8, "{bit:?} is no bit of a special function register");
            }
        }
        let mut machine = Machine {
            bus: Bus {
                code: Code { bytes: Vec::new() },
                xdata: Box::new(std::array::from_fn(noise)),
                iram: std::array::from_fn(noise),
                sfr: Default::default(),
                clock: 0,
                pc: 0,
                pins: Default::default(),
                overflows: [0; 8],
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
    ///
    /// PCON makes it sleep. In both states the interrupts that it could enter at this moment wake it: they are enabled,
    /// and no handler of the same or a higher priority runs. The handler returns to the instruction after the one that
    /// wrote PCON. In idle, time passes for the device. In power-down it does not, so there only what comes from outside
    /// the chip can wake it. `bus.clock` moves on in both, as the measure of a run.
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

    /// The time since the last reset, on the oscillator of [`Config::oscillator_hz`].
    pub fn elapsed(&self) -> Duration {
        let hz = u64::from(self.config.oscillator_hz);
        let nanos = self.bus.clock % hz * 1_000_000_000 / hz;
        Duration::from_secs(self.bus.clock / hz) + Duration::from_nanos(nanos)
    }

    /// Whether the program has come to its end: it jumps to itself or sleeps, and only a reset can change that.
    ///
    /// `true` is certain. The processor could enter no interrupt, whatever a device asks for: they are disabled, or a
    /// handler of the same or a higher priority runs. The one assumption is that no device writes PCON or a register with
    /// the enable bits by itself.
    ///
    /// `false` means that nobody knows. As long as one interrupt is enabled, a device may ask for it at any time, and
    /// the machine cannot see whether it ever will. A run that waits for the end of such a program needs a limit:
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// use mcs51_emu::{Config, Image, Machine};
    ///
    /// let mut machine = Machine::new(Config::default(), ());
    /// machine.load(&Image::from_binary(0, &[0x04, 0x80, 0xfe])); // inc a; sjmp .
    /// assert!(machine.run_until(Duration::from_secs(1), Machine::is_halted)?);
    /// # Ok::<(), mcs51_emu::Fault>(())
    /// ```
    pub fn is_halted(&self) -> bool {
        cpu::is_halted(self)
    }
}

impl Default for Config {
    fn default() -> Self {
        let interrupt = |number| Interrupt {
            number,
            enable: Bit { address: 0xa8, bit: number },
            priority: Some(Bit { address: 0xb8, bit: number }),
        };
        Config {
            iram_size: 256,
            xdata: (0..=0xffff).into(),
            interrupts: (0..6).map(interrupt).collect(),
            oscillator_hz: 12_000_000,
            clocks_per_cycle: 12,
            cycles: cpu::CYCLES,
            interrupt_cycles: 2,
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

impl Fault {
    /// The address of the instruction that did it. After a [`Fault::Device`], [`Machine::pc`] is already behind it.
    pub fn pc(&self) -> u16 {
        match *self {
            Fault::NoCode { pc, .. }
            | Fault::NoXdata { pc, .. }
            | Fault::NoIram { pc, .. }
            | Fault::UndefinedInstruction { pc }
            | Fault::Device { pc, .. } => pc,
        }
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
    fn a_configuration_that_no_8051_has_is_refused() {
        let interrupt = Interrupt { number: 6, enable: Bit { address: 0xe8, bit: 0 }, priority: None };
        let new = |config| std::panic::catch_unwind(|| Machine::new(config, ()));
        let refuses =
            |iram_size, interrupt| new(Config { iram_size, interrupts: vec![interrupt], ..Config::default() }).is_err();
        assert!(new(Config { oscillator_hz: 0, ..Config::default() }).is_err());
        assert!(new(Config { clocks_per_cycle: 0, ..Config::default() }).is_err());
        let mut cycles = Config::default().cycles;
        cycles[0x80] = 0;
        assert!(new(Config { cycles, ..Config::default() }).is_err());
        assert!(!refuses(256, interrupt));
        assert!(refuses(257, interrupt));
        assert!(refuses(256, Interrupt { number: 32, ..interrupt }));
        assert!(refuses(256, Interrupt { enable: Bit { address: 0x7f, bit: 0 }, ..interrupt }));
        assert!(refuses(256, Interrupt { priority: Some(Bit { address: 0xf8, bit: 8 }), ..interrupt }));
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
    fn clocks_become_the_time_since_the_reset() {
        let mut machine = waiting(Config::default());
        assert_eq!(machine.elapsed(), Duration::ZERO);
        machine.run_for(Duration::from_micros(1500)).unwrap();
        assert_eq!(machine.elapsed(), Duration::from_micros(1500));
        // Three weeks at a frequency that does not divide a second.
        machine.config.oscillator_hz = 11_059_200;
        machine.bus.clock = 11_059_200 * 1_814_400 + 5_529_600;
        assert_eq!(machine.elapsed(), Duration::from_millis(1_814_400_500));
        machine.bus.clock = u64::MAX;
        machine.config.oscillator_hz = u32::MAX;
        assert_eq!(machine.elapsed().as_secs(), u64::MAX / u64::from(u32::MAX));
        machine.reset();
        assert_eq!(machine.elapsed(), Duration::ZERO);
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
    fn a_clone_goes_its_own_way() {
        let mut machine = waiting(Config::default());
        machine.step().unwrap();
        let mut clone = machine.clone();
        clone.bus.xdata[5] = !machine.bus.xdata[5];
        clone.step().unwrap();
        assert_eq!((machine.bus.clock, clone.bus.clock), (24, 48));
        assert_ne!(machine.bus.xdata, clone.bus.xdata);
        assert_eq!(machine.config, clone.config);
    }

    #[test]
    fn ram_is_never_zero_at_power_on() {
        let machine = Machine::new(Config::default(), ());
        assert!(machine.bus.xdata.iter().chain(&machine.bus.iram).all(|byte| *byte != 0));
    }
}
