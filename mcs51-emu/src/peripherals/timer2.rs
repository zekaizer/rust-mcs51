use super::{MACHINE_CYCLE, STATE, check, check_clocks, divide, falls, in_power_down};
use crate::{Bit, Bus, Device, pins, sfr};

/// Bits of `T2CON`.
const OVERFLOW: u8 = 0x80;
const TRIGGERED: u8 = 0x40;
const BAUD_RATE: u8 = 0x30;
const TRIGGER_ENABLE: u8 = 0x08;
const RUN: u8 = 0x04;
const COUNTER: u8 = 0x02;
const CAPTURE: u8 = 0x01;

/// Timer 2 of the 8052: reload, capture and baud rate, as timer and as counter. It does not count down and puts no clock
/// out, which some later chips can do.
///
/// Its bits `RCLK` and `TCLK` make it a baud rate generator, whose overflows a [`Uart`](super::Uart) sees.
///
/// ```
/// use mcs51_emu::{Config, Image, Machine, peripherals::Timer2, pins, sfr};
///
/// let mut machine = Machine::new(Config::default(), Timer2::default());
/// machine.load(&Image::from_binary(0, &[
///     0x75, 0xc8, 0x0d, // mov T2CON, #0x0d ; capture at each falling edge of T2EX
///     0x00, 0x00, //       nop; nop
/// ]));
/// machine.step()?;
/// machine.step()?;
/// machine.bus.pins.drive(pins::T2EX, false);
/// machine.step()?;
/// assert_eq!(machine.bus.sfr[sfr::RCAP2L], 1);
/// # Ok::<(), mcs51_emu::Fault>(())
/// ```
#[derive(Clone, Debug, Default)]
pub struct Timer2 {
    config: Timer2Config,
    /// Clocks since the last count, without and with a baud rate.
    phase: u32,
    baud_phase: u32,
    /// The levels of the pins when they were last sampled.
    input: bool,
    trigger: bool,
}

/// Where a [`Timer2`] is in the chip. The default is the 8052.
///
/// A chip with a second timer of this kind:
///
/// ```
/// use mcs51_emu::peripherals::{Timer2, Timer2Config};
///
/// let timer3 = Timer2::new(Timer2Config {
///     control: 0xd8,
///     capture_low: 0xda,
///     capture_high: 0xdb,
///     low: 0xdc,
///     high: 0xdd,
///     interrupt: 7,
///     number: 3,
///     ..Timer2Config::default()
/// });
/// let both = (Timer2::default(), timer3);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timer2Config {
    /// The address of `T2CON`.
    pub control: u8,
    /// The address of `TL2`.
    pub low: u8,
    /// The address of `TH2`.
    pub high: u8,
    /// The address of `RCAP2L`.
    pub capture_low: u8,
    /// The address of `RCAP2H`.
    pub capture_high: u8,
    /// The pin that it counts as a counter, `T2`.
    pub input: Bit,
    /// The pin that reloads or captures it, `T2EX`.
    pub trigger: Bit,
    /// The number of the interrupt.
    pub interrupt: u8,
    /// Its entry in [`Bus::overflows`], below 8.
    pub number: usize,
    /// Clocks of the oscillator from one count to the next, and from one look at the pins to the next: 12 in the
    /// original. [`Config::clocks_per_cycle`](crate::Config::clocks_per_cycle) does not change it, see
    /// [Clocks](super#clocks).
    pub clocks_per_count: u32,
    /// The same for the counts while it gives a baud rate: 2 in the original.
    pub clocks_per_baud_count: u32,
}

impl Default for Timer2Config {
    fn default() -> Self {
        Timer2Config {
            control: sfr::T2CON,
            low: sfr::TL2,
            high: sfr::TH2,
            capture_low: sfr::RCAP2L,
            capture_high: sfr::RCAP2H,
            input: pins::T2,
            trigger: pins::T2EX,
            interrupt: 5,
            number: 2,
            clocks_per_count: MACHINE_CYCLE,
            clocks_per_baud_count: STATE,
        }
    }
}

impl Timer2 {
    /// A timer at another place than that of the 8052.
    ///
    /// # Panics
    ///
    /// If `config` has a register below 0x80, a bit or a number above 7, an interrupt above 31 or a count of 0 clocks.
    pub fn new(config: Timer2Config) -> Self {
        let Timer2Config { control, low, high, capture_low, capture_high, input, trigger, interrupt, number, .. } =
            config;
        check(&[control, low, high, capture_low, capture_high], &[input, trigger], &[number], &[interrupt]);
        check_clocks(&[config.clocks_per_count, config.clocks_per_baud_count]);
        Timer2 { config, ..Timer2::default() }
    }

    /// Whether the register at `address` is one of this part.
    fn owns(&self, address: u8) -> bool {
        let Timer2Config { control, low, high, capture_low, capture_high, .. } = self.config;
        [control, low, high, capture_low, capture_high].contains(&address)
    }
}

impl Device for Timer2 {
    fn reset(&mut self, _: &mut Bus) {
        *self = Timer2::new(self.config);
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
        let Timer2Config { control: address, low, high, capture_low, capture_high, number, .. } = self.config;
        let control = bus.sfr[address];
        let gives_baud_rate = control & BAUD_RATE != 0;
        let pulses = divide(&mut self.phase, self.config.clocks_per_count, clocks);
        let baud_pulses = divide(&mut self.baud_phase, self.config.clocks_per_baud_count, clocks);
        // A pin changes only between two calls, so there is at most one edge in each.
        let input_falls = pulses > 0 && falls(&mut self.input, bus.pins.level(self.config.input));
        let trigger_falls = pulses > 0 && falls(&mut self.trigger, bus.pins.level(self.config.trigger));

        if control & TRIGGER_ENABLE != 0 && trigger_falls {
            bus.sfr[address] |= TRIGGERED;
            if !gives_baud_rate {
                let (count, capture) = ([low, high], [capture_low, capture_high]);
                let (from, to) = if control & CAPTURE != 0 { (count, capture) } else { (capture, count) };
                bus.sfr[to[0]] = bus.sfr[from[0]];
                bus.sfr[to[1]] = bus.sfr[from[1]];
            }
        }

        bus.overflows[number] = 0;
        let counts = if control & RUN == 0 {
            0
        } else if control & COUNTER != 0 {
            input_falls.into()
        } else if gives_baud_rate {
            baud_pulses
        } else {
            pulses
        };
        for _ in 0..counts {
            let count = u16::from_le_bytes([bus.sfr[low], bus.sfr[high]]).wrapping_add(1);
            [bus.sfr[low], bus.sfr[high]] = count.to_le_bytes();
            if count == 0 {
                bus.overflows[number] += 1;
                if !gives_baud_rate {
                    bus.sfr[address] |= OVERFLOW;
                }
                if gives_baud_rate || control & CAPTURE == 0 {
                    [bus.sfr[low], bus.sfr[high]] = [bus.sfr[capture_low], bus.sfr[capture_high]];
                }
            }
        }
    }

    fn interrupts(&self, bus: &Bus) -> u32 {
        let requests = bus.sfr[self.config.control] & (OVERFLOW | TRIGGERED) != 0 && !in_power_down(bus);
        u32::from(requests) << self.config.interrupt
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::peripherals::Bench;
    use crate::sfr::{RCAP2H, RCAP2L, T2CON, TH2, TL2};
    use crate::{Config, Machine};

    const TF2: u8 = 0x80;
    const EXF2: u8 = 0x40;
    const RCLK: u8 = 0x20;
    const TCLK: u8 = 0x10;
    const EXEN2: u8 = 0x08;
    const TR2: u8 = 0x04;
    const COUNT_T2: u8 = 0x02;
    const CAPTURE: u8 = 0x01;

    /// A machine with these values in the timer and in its capture registers.
    fn machine(count: u16, capture: u16) -> Machine<Timer2> {
        let mut machine = Machine::new(Config::default(), Timer2::default());
        let ([high, low], [capture_high, capture_low]) = (count.to_be_bytes(), capture.to_be_bytes());
        for (address, value) in [(TH2, high), (TL2, low), (RCAP2H, capture_high), (RCAP2L, capture_low)] {
            machine.program_writes(address, value);
        }
        machine
    }

    fn count(machine: &Machine<Timer2>) -> u16 {
        u16::from_be_bytes([machine.bus.sfr[TH2], machine.bus.sfr[TL2]])
    }

    fn capture(machine: &Machine<Timer2>) -> u16 {
        u16::from_be_bytes([machine.bus.sfr[RCAP2H], machine.bus.sfr[RCAP2L]])
    }

    fn cycles_until_overflow(machine: &mut Machine<Timer2>) -> u32 {
        (1..100_000)
            .find(|_| {
                machine.pass_cycles(1);
                machine.bus.sfr[T2CON] & TF2 != 0
            })
            .expect("the timer never overflows")
    }

    /// Makes one falling edge and returns with the pin high again.
    fn pulse(machine: &mut Machine<Timer2>, pin: Bit) {
        machine.bus.pins.drive(pin, false);
        machine.pass_cycles(1);
        machine.bus.pins.drive(pin, true);
        machine.pass_cycles(1);
    }

    #[test]
    fn an_overflow_reloads_it() {
        let mut machine = machine(0xfffe, 0xfc18);
        machine.pass_cycles(10);
        assert_eq!(count(&machine), 0xfffe, "it does not run yet");
        machine.program_writes(T2CON, TR2);
        assert_eq!(cycles_until_overflow(&mut machine), 2);
        assert_eq!((count(&machine), machine.requests()), (0xfc18, 1 << 5));
        machine.enter_handler(5);
        assert_eq!(machine.bus.sfr[T2CON], TR2 | TF2, "only the program clears the flag");
        machine.program_writes(T2CON, TR2);
        assert_eq!(cycles_until_overflow(&mut machine), 1000);
    }

    #[test]
    fn t2ex_reloads_it_if_enabled() {
        let mut machine = machine(0x1234, 0x5678);
        pulse(&mut machine, pins::T2EX);
        assert_eq!((count(&machine), machine.bus.sfr[T2CON]), (0x1234, 0));
        machine.program_writes(T2CON, EXEN2);
        pulse(&mut machine, pins::T2EX);
        assert_eq!((count(&machine), machine.bus.sfr[T2CON]), (0x5678, EXEN2 | EXF2));
        machine.enter_handler(5);
        assert_eq!(machine.requests(), 1 << 5);
    }

    #[test]
    fn t2ex_captures_it_and_an_overflow_then_does_not_reload_it() {
        let mut machine = machine(0xfff0, 0x5678);
        machine.program_writes(T2CON, CAPTURE | EXEN2 | TR2);
        machine.pass_cycles(5);
        machine.bus.pins.drive(pins::T2EX, false);
        machine.pass_cycles(1);
        assert_eq!((capture(&machine), count(&machine)), (0xfff5, 0xfff6));
        assert_eq!(machine.bus.sfr[T2CON], CAPTURE | EXEN2 | TR2 | EXF2);
        assert_eq!(cycles_until_overflow(&mut machine), 10);
        assert_eq!((capture(&machine), count(&machine)), (0xfff5, 0));
    }

    #[test]
    fn it_counts_falling_edges_of_t2() {
        let mut machine = machine(0, 0);
        machine.program_writes(T2CON, COUNT_T2 | TR2);
        machine.pass_cycles(5);
        pulse(&mut machine, pins::T2);
        pulse(&mut machine, pins::T2);
        assert_eq!(count(&machine), 2);
    }

    #[test]
    fn a_pulse_between_two_samples_is_lost() {
        let mut machine = machine(0, 0);
        machine.program_writes(T2CON, COUNT_T2 | EXEN2 | TR2);
        machine.pass_cycles(1);
        for level in [false, true] {
            machine.bus.pins.drive(pins::T2, level);
            machine.bus.pins.drive(pins::T2EX, level);
            machine.pass_clocks(6);
        }
        assert_eq!((count(&machine), machine.bus.sfr[T2CON]), (0, COUNT_T2 | EXEN2 | TR2));
    }

    #[test]
    fn for_a_baud_rate_it_counts_every_second_clock_and_sets_no_flag() {
        for source in [RCLK, TCLK, RCLK | TCLK] {
            let mut machine = machine(0xffff, 0xfff0);
            // CAPTURE has no meaning here.
            machine.program_writes(T2CON, source | CAPTURE | TR2);
            for (clocks, overflows, value) in [(2, 1, 0xfff0), (31, 0, 0xffff), (1, 1, 0xfff0), (64, 2, 0xfff0)] {
                machine.pass_clocks(clocks);
                assert_eq!((machine.bus.overflows[2], count(&machine)), (overflows, value));
            }
            assert_eq!(machine.bus.sfr[T2CON], source | CAPTURE | TR2);

            // T2EX is only an interrupt now.
            machine.program_writes(T2CON, source | EXEN2 | TR2);
            machine.bus.pins.drive(pins::T2EX, false);
            machine.pass_clocks(12);
            assert_eq!((count(&machine), machine.bus.sfr[T2CON]), (0xfff6, source | EXEN2 | TR2 | EXF2));
        }
    }

    #[test]
    fn it_can_have_its_own_clocks_per_count() {
        for (control, clocks) in [(TR2, 5), (TR2 | TCLK, 3)] {
            let timer =
                Timer2::new(Timer2Config { clocks_per_count: 5, clocks_per_baud_count: 3, ..Timer2Config::default() });
            let mut machine = Machine::new(Config::default(), timer);
            machine.program_writes(T2CON, control);
            for step in 1..=60 {
                machine.pass_clocks(1);
                assert_eq!(machine.bus.sfr[TL2], step / clocks, "T2CON {control:#x} after {step} clocks");
            }
        }
    }

    #[test]
    fn a_long_advance_is_as_exact_as_many_short_ones() {
        let run = |control, steps: &[u32]| {
            let mut machine = machine(0xffff, 0xfffd);
            machine.program_writes(T2CON, control);
            let mut overflows = 0;
            for clocks in steps.iter().cycle() {
                machine.pass_clocks(*clocks);
                overflows += machine.bus.overflows[2];
                if machine.bus.clock == 4800 {
                    break;
                }
            }
            (overflows, count(&machine), machine.bus.sfr[T2CON])
        };
        for control in [TR2, TR2 | CAPTURE, TR2 | TCLK] {
            let expected = run(control, &[12]);
            for steps in [&[48][..], &[1], &[12, 24, 48, 12], &[4800], &[7, 5]] {
                assert_eq!(run(control, steps), expected, "T2CON {control:#x}, steps {steps:?}");
            }
        }
        assert_eq!((run(TR2, &[48]).0, run(TR2 | TCLK, &[48]).0), (1 + 399 / 3, 1 + 2399 / 3));
    }

    #[test]
    fn a_second_one_works_beside_it() {
        let second = Timer2::new(Timer2Config {
            control: 0xd8,
            low: 0xdc,
            high: 0xdd,
            interrupt: 7,
            number: 3,
            ..Timer2Config::default()
        });
        let mut machine = Machine::new(Config::default(), (Timer2::default(), second));
        machine.program_writes(T2CON, TR2);
        machine.program_writes(0xd8, TR2);
        machine.program_writes(0xdc, 0xff);
        machine.program_writes(0xdd, 0xff);
        machine.pass_cycles(1);
        assert_eq!((machine.bus.sfr[TL2], machine.bus.overflows), (1, [0, 0, 0, 1, 0, 0, 0, 0]));
        assert_eq!(machine.requests(), 1 << 7);
    }
}
