//! The comparison that every test here uses.

use std::fmt;

use mcs51_emu::peripherals::Standard8052;
use mcs51_emu::pins::Pins;
use mcs51_emu::sfr::{IE, IP, PCON, TL0, TL1, TMOD};
use mcs51_emu::{Bit, Bus, Config, Device, Fault, Image, Machine};

use crate::s51::{self, End, File, Levels};
use crate::state::{PORTS, State};

const RETI: u8 = 0x32;
/// Points in time at which the search for a difference looks for an earlier one.
const SAMPLES: u64 = 50;

/// The first instruction after which the machines differ.
#[derive(Debug)]
pub struct Difference {
    /// The instruction, disassembled.
    pub instruction: String,
    pub before: State,
    pub emulator: Result<State, Fault>,
    pub ucsim: State,
}

/// A program on both machines, from the same contents of RAM.
pub struct Comparison<'a> {
    image: &'a Image,
    file: File,
    seed: u32,
    levels: Levels,
}

/// Both machines at the end of a run.
pub struct Outcome {
    pub emulator: State,
    pub ucsim: State,
    /// Why the emulator went no further. Then both states are those before that instruction.
    pub fault: Option<Fault>,
    /// The next instruction, disassembled.
    next: String,
    pub sent: Sent,
}

/// What each machine has sent over the serial port.
#[derive(Debug, PartialEq, Eq)]
pub struct Sent {
    pub emulator: Vec<u8>,
    pub ucsim: Vec<u8>,
}

impl Outcome {
    /// Whether all of the state is the same, and the emulator went on to the end.
    pub fn is_same(&self) -> bool {
        self.fault.is_none() && self.emulator == self.ucsim
    }
}

impl<'a> Comparison<'a> {
    /// `seed` decides the contents of RAM.
    pub fn new(image: &'a Image, seed: u32, levels: Levels) -> Self {
        Comparison { image, file: File::of(image), seed, levels }
    }

    /// Runs the program to `end` on both machines, or to the instruction that ends the run of the emulator with a fault. An
    /// error if ucsim gives no result.
    pub fn run(&self, end: End) -> Result<Outcome, String> {
        let start = s51::start(self.seed)?;
        let (Emulation { mut machine }, fault) = Emulation::run(self, &start, end);
        let end = if fault.is_some() { End::Clock(machine.bus.clock) } else { end };
        let run = s51::run(&self.file, self.seed, self.levels, end)?;
        if let End::Clock(_) = end
            && fault.is_none()
            && run.end.clock > machine.bus.clock
        {
            // An instruction and the entry of an interrupt after it are one step for ucsim, so it goes further.
            return self.run(End::Clock(run.end.clock));
        }
        let sent = Sent { emulator: machine.device.device.uart.sent().to_vec(), ucsim: run.sent };
        Ok(Outcome { emulator: State::of(&mut machine), ucsim: run.end, fault, next: run.next, sent })
    }

    /// Finds the first difference on the way to `end`, where the machines differ.
    pub fn first_difference(&self, end: End) -> Result<Difference, String> {
        let Outcome { emulator, ucsim, fault, .. } = self.run(end)?;
        // The run has to go on after the state before a fault to show the fault.
        let different = emulator.clock.max(ucsim.clock) + u64::from(fault.is_some());
        let mut difference = self.a_difference(different)?;
        // States can become the same again, so there may be one before.
        let mut clock = 0;
        while clock < difference.before.clock {
            if self.run(End::Clock(clock))?.is_same() {
                clock += (difference.before.clock / SAMPLES).max(1);
            } else {
                difference = self.a_difference(clock)?;
                clock = 0;
            }
        }
        Ok(difference)
    }

    /// Finds an instruction before which the machines agree and after which they do not. They do not at `different`.
    fn a_difference(&self, mut different: u64) -> Result<Difference, String> {
        let mut same = 0;
        let mut before = self.run(End::Clock(0))?;
        if !before.is_same() {
            before.next = "reset".into();
            different = 0;
        }
        while same + 1 < different {
            let middle = same + (different - same) / 2;
            let outcome = self.run(End::Clock(middle))?;
            if outcome.is_same() {
                same = middle;
                before = outcome;
            } else {
                different = middle;
            }
        }
        let after = self.run(End::Clock(different))?;
        Ok(Difference {
            instruction: before.next,
            before: before.ucsim,
            emulator: after.fault.map_or(Ok(after.emulator), Err),
            ucsim: after.ucsim,
        })
    }

    /// The program from `start` to `end` with the names of the instructions.
    pub fn listing(&self, start: u16, end: u16) -> Result<String, String> {
        s51::disassemble(&self.file, start, end)
    }

    /// The end of the program: the instruction that it stops at, or `limit` if it does not stop before.
    pub fn end(&self, limit: u64) -> Result<End, String> {
        let (run, _) = Emulation::until(self, &s51::start(self.seed)?, limit, Machine::is_halted);
        let Machine { bus, pc, .. } = &run.machine;
        // ucsim does not arrive at an instruction that it sleeps in front of.
        let stops = run.machine.is_halted() && bus.sfr[PCON] & 3 == 0;
        Ok(if stops { End::Before { address: *pc, limit: 2 * limit } } else { End::Clock(limit) })
    }
}

/// Sets the side of the world outside of all pins.
pub fn drive(pins: &mut Pins, levels: Levels) {
    for (address, level) in PORTS.into_iter().zip(levels) {
        for bit in 0..8 {
            pins.drive(Bit { address, bit }, level >> bit & 1 != 0);
        }
    }
}

/// The emulator with the time of ucsim.
struct Emulation {
    machine: Machine<LikeUcsim>,
}

impl Emulation {
    /// Runs to `end`, or to the instruction that ends the run with a fault.
    fn run(comparison: &Comparison, start: &State, end: End) -> (Self, Option<Fault>) {
        match end {
            End::Before { address, limit } => Self::until(comparison, start, limit, |machine| machine.pc == address),
            End::Clock(clock) => Self::until(comparison, start, clock, |_| false),
        }
    }

    /// Runs to `limit`, to the state `done`, or to the instruction that ends the run with a fault.
    fn until(
        comparison: &Comparison,
        start: &State,
        limit: u64,
        done: impl Fn(&Machine<LikeUcsim>) -> bool,
    ) -> (Self, Option<Fault>) {
        let config = Config { interrupt_cycles: 1, ..Config::default() };
        let mut run = Emulation { machine: Machine::new(config, LikeUcsim::default()) };
        run.machine.load(comparison.image);
        run.machine.bus.iram = start.iram;
        run.machine.bus.xdata = start.xdata.clone();
        drive(&mut run.machine.bus.pins, comparison.levels);
        while run.machine.bus.clock < limit && !done(&run.machine) {
            let before = run.machine.bus.clock;
            if let Err(fault) = run.step() {
                // The time of the instruction has passed, and the devices have seen it.
                return (Self::run(comparison, start, End::Clock(before)).0, Some(fault));
            }
        }
        (run, None)
    }

    fn step(&mut self) -> Result<(), Fault> {
        let Machine { bus, device, pc, .. } = &mut self.machine;
        device.returns = bus.code.read((*pc).into()) == Some(RETI);
        self.machine.step()?;
        self.machine.device.catch_up(&mut self.machine.bus);
        Ok(())
    }
}

/// Passes time to the device the way ucsim does. `known.rs` has each of these differences.
#[derive(Default)]
struct LikeUcsim {
    device: Standard8052,
    /// The time that the device still has to see.
    clocks: u32,
    /// The priorities of the handlers that run, the last one entered last.
    levels: Vec<bool>,
    /// The next instruction ends a handler, if no interrupt comes before it.
    returns: bool,
    /// A handler has not yet done an instruction.
    entered: bool,
}

impl LikeUcsim {
    /// Comes after each step of the machine.
    fn catch_up(&mut self, bus: &mut Bus) {
        if self.returns {
            self.levels.pop();
        }
        // The step was an entry if there is no time left.
        self.entered = self.clocks == 0;
        let count = [bus.sfr[TL0], bus.sfr[TL1]];
        self.device.advance(std::mem::take(&mut self.clocks), bus);
        for (timer, (register, count)) in [TL0, TL1].into_iter().zip(count).enumerate() {
            let mode = bus.sfr[TMOD] >> (4 * timer) & 3;
            if mode == 0 && bus.sfr[register] & 0xe0 != count & 0xe0 {
                bus.sfr[register] &= 0x1f;
            }
        }
    }
}

impl Device for LikeUcsim {
    fn reset(&mut self, bus: &mut Bus) {
        self.device.reset(bus);
    }

    fn read_sfr(&mut self, address: u8, latch: bool, bus: &mut Bus) -> Option<u8> {
        self.device.read_sfr(address, latch, bus)
    }

    fn write_sfr(&mut self, address: u8, value: u8, bus: &mut Bus) -> bool {
        self.device.write_sfr(address, value, bus)
    }

    fn advance(&mut self, clocks: u32, _: &mut Bus) {
        self.clocks = clocks;
    }

    fn interrupts(&self, bus: &Bus) -> u32 {
        if self.entered {
            return 0;
        }
        let requests = self.device.interrupts(bus) & u32::from(bus.sfr[IE]);
        let first = (0..6).find(|number| {
            let high = bus.sfr[IP] >> number & 1 != 0;
            requests >> number & 1 != 0 && self.levels.last().is_none_or(|level| high && !level)
        });
        first.map_or(0, |number| 1 << number)
    }

    fn enter_interrupt(&mut self, number: u8, bus: &mut Bus) {
        self.clocks = 0;
        self.returns = false;
        self.levels.push(bus.sfr[IP] >> number & 1 != 0);
        self.device.enter_interrupt(number, bus);
    }
}

impl fmt::Display for Difference {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        writeln!(f, "after `{}`", self.instruction)?;
        match &self.emulator {
            Err(fault) => writeln!(f, "    mcs51-emu: {fault}")?,
            Ok(state) => {
                for (place, emulator, ucsim) in state.differences(&self.ucsim) {
                    writeln!(f, "    {place}: {emulator:#04x} in mcs51-emu, {ucsim:#04x} in ucsim")?;
                }
            }
        }
        write!(f, "    before: {:?}", self.before)
    }
}
