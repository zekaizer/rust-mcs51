use super::{MACHINE_CYCLE, check, check_clocks, divide, falls, in_power_down};
use crate::{Bit, Bus, Device, pins, sfr};

/// Bits of `TCON` for timer 0. Those for timer 1 are two places higher.
const RUN: u8 = 0x10;
const OVERFLOW: u8 = 0x20;

/// Bits of `TMOD` for timer 0. Those for timer 1 are four places higher.
const GATE: u8 = 0x08;
const COUNTER: u8 = 0x04;
const MODE: u8 = 0x03;

/// Timers 0 and 1 of the 8051, in all modes and as counters. They share `TMOD` and `TCON`, so they are one part.
///
/// ```
/// use mcs51_emu::{Bit, Config, Image, Machine, peripherals::Timers, sfr};
/// use std::time::Duration;
///
/// const TF0: Bit = Bit { address: sfr::TCON, bit: 5 };
///
/// let mut machine = Machine::new(Config::default(), Timers::default());
/// machine.load(&Image::from_binary(0, &[
///     0x75, 0x89, 0x01, // mov TMOD, #1
///     0x75, 0x8c, 0xfc, // mov TH0, #0xfc
///     0x75, 0x8a, 0x18, // mov TL0, #0x18
///     0xd2, 0x8c, //       setb TR0
///     0x80, 0xfe, //       sjmp .
/// ]));
/// let start = 7 * 12;
/// machine.run_until(Duration::from_millis(2), |machine| machine.bus.sfr.bit(TF0))?;
/// assert_eq!(machine.bus.clock - start, 1000 * 12);
/// # Ok::<(), mcs51_emu::Fault>(())
/// ```
#[derive(Clone, Debug, Default)]
pub struct Timers {
    config: TimersConfig,
    /// Clocks since the last count of each.
    phases: [u32; 2],
    /// The levels of the inputs when they were last sampled.
    sampled: [bool; 2],
}

/// Where [`Timers`] are in the chip. The default is the 8051. Each pair is for timer 0 and timer 1.
///
/// Timers that count edges on other pins:
///
/// ```
/// use mcs51_emu::{Bit, peripherals::{Timers, TimersConfig}, sfr};
///
/// let inputs = [Bit { address: sfr::P1, bit: 4 }, Bit { address: sfr::P1, bit: 5 }];
/// let timers = Timers::new(TimersConfig { inputs, ..TimersConfig::default() });
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimersConfig {
    /// The address of `TCON`.
    pub control: u8,
    /// The address of `TMOD`.
    pub mode: u8,
    /// The addresses of `TL0` and `TL1`.
    pub low: [u8; 2],
    /// The addresses of `TH0` and `TH1`.
    pub high: [u8; 2],
    /// The pins that a timer counts as a counter.
    pub inputs: [Bit; 2],
    /// The pins that stop a timer with a set `GATE` bit while they are low.
    pub gates: [Bit; 2],
    /// The numbers of the interrupts.
    pub interrupts: [u8; 2],
    /// The entries of the timers in [`Bus::overflows`], below 8.
    pub numbers: [usize; 2],
    /// Clocks of the oscillator from one count to the next, and from one look at the pins to the next: 12 in the
    /// original. [`Config::clocks_per_cycle`](crate::Config::clocks_per_cycle) does not change it, see
    /// [Clocks](super#clocks).
    pub clocks_per_count: [u32; 2],
}

impl Default for TimersConfig {
    fn default() -> Self {
        TimersConfig {
            control: sfr::TCON,
            mode: sfr::TMOD,
            low: [sfr::TL0, sfr::TL1],
            high: [sfr::TH0, sfr::TH1],
            inputs: [pins::T0, pins::T1],
            gates: [pins::INT0, pins::INT1],
            interrupts: [1, 3],
            numbers: [0, 1],
            clocks_per_count: [MACHINE_CYCLE; 2],
        }
    }
}

impl Timers {
    /// Timers at another place than those of the 8051.
    ///
    /// # Panics
    ///
    /// If `config` has a register below 0x80, a bit or a number above 7, an interrupt above 31 or a count of 0 clocks.
    pub fn new(config: TimersConfig) -> Self {
        let TimersConfig { control, mode, low, high, inputs, gates, interrupts, numbers, clocks_per_count } = config;
        check(&[control, mode, low[0], low[1], high[0], high[1]], &[inputs, gates].concat(), &numbers, &interrupts);
        check_clocks(&clocks_per_count);
        Timers { config, ..Timers::default() }
    }

    /// Whether the register at `address` is one of this part.
    fn owns(&self, address: u8) -> bool {
        let TimersConfig { control, mode, low, high, .. } = self.config;
        [control, mode].contains(&address) || low.contains(&address) || high.contains(&address)
    }

    /// Lets a timer look at its pins and count if it has to.
    fn pulse(&mut self, timer: usize, bus: &mut Bus) {
        let TimersConfig { control, mode, inputs, gates, numbers, .. } = self.config;
        let (run, modes) = (bus.sfr[control], bus.sfr[mode]);
        // In mode 3 the upper half of timer 0 is a timer that has the run bit and the flag of timer 1.
        let split = modes & MODE == 3;
        let mode = modes >> (4 * timer);
        let lost_its_bits = timer == 1 && split;
        let falls = falls(&mut self.sampled[timer], bus.pins.level(inputs[timer]));
        let runs = (run & RUN << (2 * timer) != 0 || lost_its_bits)
            && (mode & GATE == 0 || bus.pins.level(gates[timer]))
            && (mode & COUNTER == 0 || falls);
        if runs && self.count(timer, mode & MODE, bus) {
            bus.overflows[numbers[timer]] += 1;
            if !lost_its_bits {
                bus.sfr[control] |= OVERFLOW << (2 * timer);
            }
        }
        if timer == 0 && split && run & RUN << 2 != 0 && increment(&mut bus.sfr[self.config.high[0]]) {
            bus.sfr[control] |= OVERFLOW << 2;
        }
    }

    /// Counts one up. Returns whether the timer overflows.
    fn count(&self, timer: usize, mode: u8, bus: &mut Bus) -> bool {
        let (low, high) = (self.config.low[timer], self.config.high[timer]);
        match mode {
            0 => {
                // The manual calls the upper three bits undefined. Here they count as well.
                increment(&mut bus.sfr[low]);
                bus.sfr[low] & 0x1f == 0 && increment(&mut bus.sfr[high])
            }
            1 => increment(&mut bus.sfr[low]) && increment(&mut bus.sfr[high]),
            2 => {
                let overflows = increment(&mut bus.sfr[low]);
                if overflows {
                    bus.sfr[low] = bus.sfr[high];
                }
                overflows
            }
            _ => timer == 0 && increment(&mut bus.sfr[low]),
        }
    }
}

/// Counts a register one up. Returns whether it overflows.
fn increment(register: &mut u8) -> bool {
    *register = register.wrapping_add(1);
    *register == 0
}

impl Device for Timers {
    fn reset(&mut self, _: &mut Bus) {
        *self = Timers::new(self.config);
    }

    fn read_sfr(&mut self, address: u8, _: bool, bus: &mut Bus) -> Option<u8> {
        self.owns(address).then(|| bus.sfr[address])
    }

    fn write_sfr(&mut self, address: u8, value: u8, bus: &mut Bus) -> bool {
        if self.owns(address) {
            bus.sfr[address] = value;
        }
        self.owns(address)
    }

    fn advance(&mut self, clocks: u32, bus: &mut Bus) {
        for number in self.config.numbers {
            bus.overflows[number] = 0;
        }
        for timer in 0..2 {
            for _ in 0..divide(&mut self.phases[timer], self.config.clocks_per_count[timer], clocks) {
                self.pulse(timer, bus);
            }
        }
    }

    fn interrupts(&self, bus: &Bus) -> u32 {
        if in_power_down(bus) {
            return 0;
        }
        let flag = |timer: usize| u32::from(bus.sfr[self.config.control] & OVERFLOW << (2 * timer) != 0);
        flag(0) << self.config.interrupts[0] | flag(1) << self.config.interrupts[1]
    }

    fn enter_interrupt(&mut self, number: u8, bus: &mut Bus) {
        for timer in 0..2 {
            if number == self.config.interrupts[timer] {
                bus.sfr[self.config.control] &= !(OVERFLOW << (2 * timer));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::peripherals::Bench;
    use crate::sfr::{TCON, TH0, TH1, TL0, TL1, TMOD};
    use crate::{Config, Machine};

    const TR0: u8 = 0x10;
    const TR1: u8 = 0x40;
    const TF0: u8 = 0x20;
    const TF1: u8 = 0x80;

    fn machine(registers: &[(u8, u8)]) -> Machine<Timers> {
        let mut machine = Machine::new(Config::default(), Timers::default());
        for (address, value) in registers {
            machine.program_writes(*address, *value);
        }
        machine
    }

    /// The machine cycles until one of the flags rises.
    fn cycles_until(machine: &mut Machine<Timers>, flags: u8) -> u32 {
        (1..100_000)
            .find(|_| {
                machine.pass_cycles(1);
                machine.bus.sfr[TCON] & flags != 0
            })
            .expect("the flag never rises")
    }

    #[test]
    fn a_timer_that_does_not_run_keeps_its_count() {
        let mut machine = machine(&[(TMOD, 0x11), (TL0, 5), (TL1, 6)]);
        machine.pass_cycles(100);
        assert_eq!((machine.bus.sfr[TL0], machine.bus.sfr[TL1]), (5, 6));
    }

    #[test]
    fn an_overflow_comes_after_the_cycles_that_are_missing_to_it() {
        for (mode, high, low, cycles) in [
            (0, 0x00, 0x00, 0x2000),
            (0, 0xff, 0x1e, 2),
            (1, 0x00, 0x00, 0x1_0000),
            (1, 0xfc, 0x18, 1000),
            (2, 0x00, 0x00, 0x100),
            (2, 0x00, 0xfd, 3),
        ] {
            let mut timer0 = machine(&[(TMOD, mode), (TH0, high), (TL0, low), (TCON, TR0)]);
            assert_eq!(cycles_until(&mut timer0, TF0 | TF1), cycles, "timer 0, mode {mode}");
            assert_eq!((timer0.bus.sfr[TCON], timer0.requests()), (TR0 | TF0, 1 << 1));
            let mut timer1 = machine(&[(TMOD, mode << 4), (TH1, high), (TL1, low), (TCON, TR1)]);
            assert_eq!(cycles_until(&mut timer1, TF0 | TF1), cycles, "timer 1, mode {mode}");
            assert_eq!((timer1.bus.sfr[TCON], timer1.requests()), (TR1 | TF1, 1 << 3));
        }
    }

    #[test]
    fn mode_2_reloads_and_goes_on() {
        let mut machine = machine(&[(TMOD, 0x02), (TH0, 0xfa), (TL0, 0xff), (TCON, TR0)]);
        assert_eq!(cycles_until(&mut machine, TF0), 1);
        assert_eq!((machine.bus.sfr[TL0], machine.bus.sfr[TH0]), (0xfa, 0xfa));
        for _ in 0..3 {
            machine.enter_handler(1);
            assert_eq!(machine.bus.sfr[TCON], TR0, "hardware clears the flag on entry");
            assert_eq!(cycles_until(&mut machine, TF0), 6);
        }
    }

    #[test]
    fn mode_3_splits_timer_0_and_lets_timer_1_run_without_a_flag() {
        let mut machine = machine(&[(TMOD, 0x23), (TL0, 0xfe), (TH0, 0xfb), (TH1, 0xfd), (TL1, 0xfd), (TCON, TR0)]);
        assert_eq!(cycles_until(&mut machine, TF0 | TF1), 2);
        assert_eq!(machine.bus.sfr[TCON], TR0 | TF0);
        assert_eq!((machine.bus.sfr[TH0], machine.bus.sfr[TL1]), (0xfb, 0xff), "TR1 belongs to TH0 now");

        machine.program_writes(TCON, TR1);
        assert_eq!(cycles_until(&mut machine, TF0 | TF1), 5);
        assert_eq!(machine.bus.sfr[TCON], TR1 | TF1);
        machine.enter_handler(3);
        assert_eq!(machine.bus.sfr[TCON], TR1);

        machine.program_writes(TL1, 0xff);
        machine.pass_cycles(1);
        assert_eq!((machine.bus.overflows[1], machine.bus.sfr[TCON]), (1, TR1));
        machine.program_writes(TMOD, 0x33);
        machine.pass_cycles(10);
        assert_eq!(machine.bus.sfr[TL1], 0xfd, "mode 3 stops timer 1");
    }

    #[test]
    fn the_gate_stops_a_timer_while_its_interrupt_pin_is_low() {
        for (tmod, tcon, low, pin) in [(0x09, TR0, TL0, pins::INT0), (0x90, TR1, TL1, pins::INT1)] {
            let mut machine = machine(&[(TMOD, tmod), (TCON, tcon)]);
            machine.pass_cycles(3);
            machine.bus.pins.drive(pin, false);
            machine.pass_cycles(3);
            assert_eq!(machine.bus.sfr[low], 3);
            machine.bus.pins.drive(pin, true);
            machine.pass_cycles(3);
            assert_eq!(machine.bus.sfr[low], 6);
        }
    }

    #[test]
    fn a_counter_counts_falling_edges() {
        for (tmod, tcon, low, pin) in [(0x05, TR0, TL0, pins::T0), (0x50, TR1, TL1, pins::T1)] {
            let mut machine = machine(&[(TMOD, tmod), (TCON, tcon)]);
            machine.pass_cycles(5);
            assert_eq!(machine.bus.sfr[low], 0);
            for count in 1..4 {
                machine.bus.pins.drive(pin, false);
                machine.pass_clocks(48);
                assert_eq!(machine.bus.sfr[low], count, "one edge counts once, however long the instruction");
                machine.bus.pins.drive(pin, true);
                machine.pass_cycles(1);
                assert_eq!(machine.bus.sfr[low], count);
            }
        }
    }

    #[test]
    fn a_pulse_between_two_samples_is_lost() {
        let mut machine = machine(&[(TMOD, 0x05), (TCON, TR0)]);
        machine.pass_cycles(1);
        machine.bus.pins.drive(pins::T0, false);
        machine.pass_clocks(6);
        machine.bus.pins.drive(pins::T0, true);
        machine.pass_clocks(6);
        assert_eq!(machine.bus.sfr[TL0], 0);
    }

    #[test]
    fn each_timer_can_have_its_own_clocks_per_count() {
        let run = |tmod, steps: &[u32]| {
            let timers = Timers::new(TimersConfig { clocks_per_count: [6, 1], ..TimersConfig::default() });
            let mut machine = Machine::new(Config::default(), timers);
            for (address, value) in [(TMOD, tmod), (TH0, 0xff), (TL0, 0xfe), (TH1, 0xff), (TCON, TR0 | TR1)] {
                machine.program_writes(address, value);
            }
            for clocks in steps {
                machine.pass_clocks(*clocks);
            }
            [TCON, TL0, TH0, TL1, TH1].map(|address| machine.bus.sfr[address])
        };
        let both = TR0 | TR1;
        for steps in [&[30][..], &[1; 30], &[7, 5, 11, 7]] {
            assert_eq!(run(0x11, steps), [both | TF0, 3, 0, 30, 0xff], "mode 1, steps {steps:?}");
            assert_eq!(run(0x23, steps), [both | TF0 | TF1, 3, 4, 30, 0xff], "mode 3, steps {steps:?}");
        }
    }

    #[test]
    fn a_faster_timer_sees_a_shorter_pulse() {
        let timers = Timers::new(TimersConfig { clocks_per_count: [6, 12], ..TimersConfig::default() });
        let mut machine = Machine::new(Config::default(), timers);
        machine.program_writes(TMOD, 0x55);
        machine.program_writes(TCON, TR0 | TR1);
        machine.pass_cycles(1);
        for level in [false, true] {
            machine.bus.pins.drive(pins::T0, level);
            machine.bus.pins.drive(pins::T1, level);
            machine.pass_clocks(6);
        }
        assert_eq!((machine.bus.sfr[TL0], machine.bus.sfr[TL1]), (1, 0));
    }

    #[test]
    fn a_long_advance_is_as_exact_as_many_short_ones() {
        let run = |tmod, steps: &[u32]| {
            let mut machine = machine(&[(TMOD, tmod), (TH0, 0xff), (TL0, 0xff), (TH1, 0xff), (TCON, TR0 | TR1)]);
            let mut overflows = [0; 2];
            for clocks in steps.iter().cycle() {
                machine.pass_clocks(*clocks);
                overflows[0] += machine.bus.overflows[0];
                overflows[1] += machine.bus.overflows[1];
                if machine.bus.clock == 4800 {
                    break;
                }
            }
            (overflows, [TCON, TL0, TH0, TL1, TH1].map(|address| machine.bus.sfr[address]))
        };
        for tmod in (0..=0x33).filter(|tmod| tmod & 0xcc == 0) {
            let expected = run(tmod, &[12]);
            assert_ne!(expected.0, [0, 0]);
            for steps in [&[48][..], &[1], &[12, 24, 48, 12], &[4800], &[7, 5]] {
                assert_eq!(run(tmod, steps), expected, "TMOD {tmod:#x}, steps {steps:?}");
            }
        }
    }
}
