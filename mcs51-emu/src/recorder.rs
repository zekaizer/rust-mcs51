use std::fmt;

use crate::{Bus, Device};

/// Notes what the program does with the registers of a device.
///
/// It stands around the device and changes nothing for the program. A test uses the record to check the order in which a
/// driver touches the hardware, or that two builds of a firmware do the same to it:
///
/// ```
/// use mcs51_emu::{Address, Config, Effect::*, Image, Machine, Recorder, peripherals::Standard8052, sfr};
/// use std::time::Duration;
///
/// let run = |program: &[u8]| {
///     let mut machine = Machine::new(Config::default(), Recorder::new(Standard8052::default()));
///     machine.load(&Image::from_binary(0, program));
///     machine.run_until(Duration::from_millis(1), Machine::is_halted)?;
///     Ok::<_, mcs51_emu::Fault>(machine.device.effects())
/// };
/// let first = run(&[
///     0x75, 0x90, 0x01, // mov P1, #1
///     0x75, 0xa0, 0x02, // mov P2, #2
///     0x80, 0xfe, //       sjmp .
/// ])?;
/// let second = run(&[
///     0x74, 0x01, 0xf5, 0x90, // mov a, #1 ; mov P1, a
///     0x04, 0xf5, 0xa0, //       inc a ; mov P2, a
///     0x80, 0xfe, //             sjmp .
/// ])?;
/// assert_eq!(first, [Write(Address::Sfr(sfr::P1), 1), Write(Address::Sfr(sfr::P2), 2)]);
/// assert_eq!(first, second);
/// # Ok::<(), mcs51_emu::Fault>(())
/// ```
#[derive(Clone, Debug, Default)]
pub struct Recorder<D> {
    /// The device.
    pub inner: D,
    accesses: Vec<Access>,
}

/// One access of the program to a register.
///
/// ```
/// use mcs51_emu::{Address, Config, Effect, Image, Machine, Recorder, peripherals::Ports, sfr};
///
/// let mut machine = Machine::new(Config::default(), Recorder::new(Ports::default()));
/// machine.load(&Image::from_binary(0, &[0x00, 0x75, 0x90, 0x01])); // nop ; mov P1, #1
/// machine.step()?;
/// machine.step()?;
/// let access = machine.device.accesses()[0];
/// assert_eq!((access.clock, access.pc), (36, 1));
/// assert_eq!(access.effect, Effect::Write(Address::Sfr(sfr::P1), 1));
/// # Ok::<(), mcs51_emu::Fault>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Access {
    /// [`Bus::clock`] at the access.
    pub clock: u64,
    /// The address of the instruction.
    pub pc: u16,
    /// What it did.
    pub effect: Effect,
}

/// An access as the hardware sees it, with the value that it read or wrote.
///
/// ```
/// use mcs51_emu::{Address, Effect};
///
/// let effect = Effect::Write(Address::Xdata(4096), 10);
/// assert_eq!(format!("{effect:?}"), "Write(Xdata(0x1000), 0x0a)");
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[expect(missing_docs, reason = "the names say it")]
pub enum Effect {
    Read(Address, u8),
    Write(Address, u8),
}

/// The address of a register.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Address {
    /// A special function register.
    Sfr(u8),
    /// A register in XDATA.
    Xdata(u16),
}

impl<D> Recorder<D> {
    /// A recorder around `inner`.
    pub fn new(inner: D) -> Self {
        Recorder { inner, accesses: Vec::new() }
    }

    /// All accesses since the recorder was made, at the addresses for which the device answers. An instruction that writes
    /// a register back, such as `setb`, counts as a write.
    pub fn accesses(&self) -> &[Access] {
        &self.accesses
    }

    /// The accesses without their time and place, which differ from build to build. Reads of the same register that give
    /// the same value and follow each other count once, because a loop that waits for a flag takes more or fewer turns.
    ///
    /// Where each read counts, as for a FIFO, compare [`Recorder::accesses`].
    pub fn effects(&self) -> Vec<Effect> {
        let mut effects: Vec<_> = self.accesses.iter().map(|access| access.effect).collect();
        effects.dedup_by(|next, last| next == last && matches!(next, Effect::Read(..)));
        effects
    }
}

/// As in the program text, with the numbers in hexadecimal: `Write(Xdata(0x1000), 0x01)`.
impl fmt::Debug for Effect {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let (name, address, value) = match self {
            Effect::Read(address, value) => ("Read", address, value),
            Effect::Write(address, value) => ("Write", address, value),
        };
        write!(f, "{name}({address:?}, {value:#04x})")
    }
}

/// As in the program text, with the number in hexadecimal: `Sfr(0x90)`.
impl fmt::Debug for Address {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Address::Sfr(address) => write!(f, "Sfr({address:#04x})"),
            Address::Xdata(address) => write!(f, "Xdata({address:#06x})"),
        }
    }
}

impl<D> Recorder<D> {
    fn note(&mut self, effect: Effect, bus: &Bus) {
        self.accesses.push(Access { clock: bus.clock, pc: bus.pc, effect });
    }
}

impl<D: Device> Device for Recorder<D> {
    fn reset(&mut self, bus: &mut Bus) {
        self.inner.reset(bus);
    }

    fn read_xdata(&mut self, address: u16, bus: &mut Bus) -> Option<u8> {
        let value = self.inner.read_xdata(address, bus)?;
        self.note(Effect::Read(Address::Xdata(address), value), bus);
        Some(value)
    }

    fn write_xdata(&mut self, address: u16, value: u8, bus: &mut Bus) -> bool {
        let done = self.inner.write_xdata(address, value, bus);
        if done {
            self.note(Effect::Write(Address::Xdata(address), value), bus);
        }
        done
    }

    fn read_sfr(&mut self, address: u8, latch: bool, bus: &mut Bus) -> Option<u8> {
        let value = self.inner.read_sfr(address, latch, bus)?;
        if !latch {
            self.note(Effect::Read(Address::Sfr(address), value), bus);
        }
        Some(value)
    }

    fn write_sfr(&mut self, address: u8, value: u8, bus: &mut Bus) -> bool {
        let done = self.inner.write_sfr(address, value, bus);
        if done {
            self.note(Effect::Write(Address::Sfr(address), value), bus);
        }
        done
    }

    fn advance(&mut self, clocks: u32, bus: &mut Bus) {
        self.inner.advance(clocks, bus);
    }

    fn interrupts(&self, bus: &Bus) -> u32 {
        self.inner.interrupts(bus)
    }

    fn enter_interrupt(&mut self, number: u8, bus: &mut Bus) {
        self.inner.enter_interrupt(number, bus);
    }

    fn code_address(&self, address: u16, bus: &Bus) -> Option<usize> {
        self.inner.code_address(address, bus)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::Address::{Sfr, Xdata};
    use super::Effect::{Read, Write};
    use super::*;
    use crate::peripherals::Standard8052;
    use crate::{Config, Image, Machine, sfr};

    /// Answers at one address of XDATA with 0 until it has been asked `busy` times, then with 1.
    struct Status {
        busy: u32,
    }

    const STATUS: u16 = 0x1000;

    impl Device for Status {
        fn read_xdata(&mut self, address: u16, _: &mut Bus) -> Option<u8> {
            (address == STATUS).then(|| {
                self.busy = self.busy.saturating_sub(1);
                u8::from(self.busy == 0)
            })
        }

        fn write_xdata(&mut self, address: u16, _: u8, _: &mut Bus) -> bool {
            address == STATUS
        }

        fn interrupts(&self, _: &Bus) -> u32 {
            1 << self.busy
        }

        fn code_address(&self, address: u16, _: &Bus) -> Option<usize> {
            Some(usize::from(address) + 0x1_0000)
        }
    }

    /// Runs until the program jumps to itself.
    fn run<D: Device>(device: D, program: &[u8]) -> Recorder<D> {
        let mut machine = Machine::new(Config::default(), Recorder::new(device));
        machine.load(&Image::from_binary(0, program));
        machine.load(&Image::from_binary(0x1_0000, program));
        assert!(machine.run_until(Duration::from_millis(1), Machine::is_halted).unwrap());
        machine.device
    }

    const POLL: [u8; 14] = [
        0x90, 0x10, 0x00, //       mov dptr, #STATUS
        0xf0, //                   movx @dptr, a
        0xe0, //             loop: movx a, @dptr
        0x60, 0xfd, //             jz loop
        0x90, 0x20, 0x00, //       mov dptr, #0x2000
        0xf0, 0xe0, //             movx @dptr, a ; movx a, @dptr
        0x80, 0xfe, //             sjmp .
    ];

    #[test]
    fn xdata_counts_where_the_device_answers() {
        let recorder = run(Status { busy: 3 }, &POLL);
        let accesses: Vec<_> =
            recorder.accesses().iter().map(|access| (access.pc, access.clock / 12, access.effect)).collect();
        let (zero, one) = (Read(Xdata(STATUS), 0), Read(Xdata(STATUS), 1));
        assert_eq!(accesses, [(3, 4, Write(Xdata(STATUS), 0)), (4, 6, zero), (4, 10, zero), (4, 14, one)]);
    }

    #[test]
    fn a_loop_that_waits_counts_once() {
        let effects = run(Status { busy: 3 }, &POLL).effects();
        assert_eq!(effects, [Write(Xdata(STATUS), 0), Read(Xdata(STATUS), 0), Read(Xdata(STATUS), 1)]);
        assert_eq!(effects, run(Status { busy: 30 }, &POLL).effects());
    }

    #[test]
    fn special_function_registers_count_where_the_device_answers() {
        let recorder = run(
            Standard8052::default(),
            &[
                0x75, 0xa8, 0x00, // mov IE, #0
                0x75, 0x89, 0x01, // mov TMOD, #1
                0x75, 0x89, 0x01, // mov TMOD, #1
                0xd2, 0x91, //       setb P1.1
                0xe5, 0x89, //       mov a, TMOD
                0xe5, 0x90, //       mov a, P1
                0x75, 0xf0, 0x05, // mov b, #5
                0x80, 0xfe, //       sjmp .
            ],
        );
        let mode = Write(Sfr(sfr::TMOD), 1);
        let expected = [mode, mode, Write(Sfr(sfr::P1), 0xff), Read(Sfr(sfr::TMOD), 1), Read(Sfr(sfr::P1), 0xff)];
        assert_eq!(recorder.effects(), expected);
    }

    #[test]
    fn everything_else_goes_through() {
        let mut machine = Machine::new(Config::default(), Recorder::new(Standard8052::default()));
        machine.bus.sfr[sfr::TCON] = 0x20;
        assert_eq!(machine.device.interrupts(&machine.bus), 1 << 1);
        machine.device.enter_interrupt(1, &mut machine.bus);
        assert_eq!(machine.device.interrupts(&machine.bus), 0);
        machine.bus.pins.set_latch(sfr::P1, 0);
        machine.reset();
        assert_eq!(machine.bus.pins.latch(sfr::P1), 0xff);
        machine.bus.sfr[sfr::TMOD] = 0x01;
        machine.bus.sfr[sfr::TCON] = 0x10;
        machine.device.advance(12, &mut machine.bus);
        assert_eq!(machine.bus.sfr[sfr::TL0], 1);
    }

    #[test]
    fn a_message_shows_hexadecimal_numbers() {
        assert_eq!(
            format!("{:?}", [Write(Xdata(4096), 10), Read(Sfr(144), 1)]),
            "[Write(Xdata(0x1000), 0x0a), Read(Sfr(0x90), 0x01)]"
        );
    }
}
