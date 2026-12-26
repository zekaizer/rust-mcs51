use std::collections::VecDeque;

use super::{MACHINE_CYCLE, STATE, check, check_clocks, divide, in_power_down};
use crate::{Bit, Bus, Device, pins, sfr};

/// Bits of `SCON`.
const ONLY_ADDRESSES: u8 = 0x20;
const RECEIVER_ON: u8 = 0x10;
const NINTH_TO_SEND: u8 = 0x08;
const NINTH_RECEIVED: u8 = 0x04;
const SENT: u8 = 0x02;
const RECEIVED: u8 = 0x01;

/// Pulses of the baud rate generator in a bit of modes 1 to 3.
const BIT: u32 = 16;

/// The serial port of the 8051 in modes 0 to 3. It works with whole bytes, but each takes the time of its bits.
///
/// The test is the other side of the line: [`Uart::sent`] is what the program has sent, [`Uart::receive`] is what comes
/// in. This program sends back what it gets:
///
/// ```
/// use mcs51_emu::{Config, Image, Machine, peripherals::{Timers, Uart}};
/// use std::time::Duration;
///
/// let config = Config { oscillator_hz: 11_059_200, ..Config::default() };
/// let mut machine = Machine::new(config, (Timers::default(), Uart::default()));
/// machine.load(&Image::from_binary(0, &[
///     0x75, 0x98, 0x52, //       mov SCON, #0x52 ; mode 1, receiver on, ready to send
///     0x75, 0x89, 0x20, //       mov TMOD, #0x20
///     0x75, 0x8d, 0xfd, //       mov TH1, #0xfd ; 9600 baud
///     0xd2, 0x8e, //             setb TR1
///     0x30, 0x98, 0xfd, // next: jnb RI, .
///     0xc2, 0x98, //             clr RI
///     0x30, 0x99, 0xfd, //       jnb TI, .
///     0xc2, 0x99, //             clr TI
///     0x85, 0x99, 0x99, //       mov SBUF, SBUF
///     0x80, 0xf1, //             sjmp next
/// ]));
///
/// machine.device.1.receive("hello");
/// machine.run_for(Duration::from_millis(7))?;
/// assert_eq!(machine.device.1.sent(), b"hello");
/// # Ok::<(), mcs51_emu::Fault>(())
/// ```
///
/// Two things that a program can only do by mistake end the run: to write `SBUF` while the byte before is still on its
/// way, and to send or receive while the latch of the port holds the pin low.
#[derive(Clone, Debug, Default)]
pub struct Uart {
    config: UartConfig,
    sent: Vec<u8>,
    sent_ninth: Vec<bool>,
    input: VecDeque<Frame>,
    lost: usize,
    /// What the transmitter does. It counts bits.
    transmission: Option<Transfer>,
    /// What the receiver does. It counts pulses of the baud rate generator, or bits in mode 0.
    reception: Option<Transfer>,
    /// The dividers: from clocks to the bits of mode 0 and to the pulses of mode 2, by two without `SMOD`, and to the bits
    /// of the transmitter.
    mode_0_phase: u32,
    mode_2_phase: u32,
    half_phase: u32,
    bit_phase: u32,
}

/// Where a [`Uart`] is in the chip and what gives its baud rate. The default is the 8052.
///
/// A second port that has only timer 1 for its baud rate:
///
/// ```
/// use mcs51_emu::{Bit, peripherals::{Uart, UartConfig}, sfr};
///
/// let second = Uart::new(UartConfig {
///     control: 0xc0,
///     data: 0xc1,
///     double_rate: Bit { address: 0xd8, bit: 7 },
///     timer2_receives: None,
///     timer2_sends: None,
///     rxd: Bit { address: sfr::P1, bit: 2 },
///     txd: Bit { address: sfr::P1, bit: 3 },
///     interrupt: 7,
///     ..UartConfig::default()
/// });
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UartConfig {
    /// The address of `SCON`.
    pub control: u8,
    /// The address of `SBUF`.
    pub data: u8,
    /// `SMOD`, which doubles the baud rate in modes 1 to 3.
    pub double_rate: Bit,
    /// The timer that gives the baud rate in modes 1 and 3: its entry in [`Bus::overflows`], below 8.
    pub timer: usize,
    /// `RCLK`: while it is 1, timer 2 gives the baud rate of the receiver, whatever `SMOD` is.
    pub timer2_receives: Option<Bit>,
    /// `TCLK`: while it is 1, timer 2 gives the baud rate of the transmitter, whatever `SMOD` is.
    pub timer2_sends: Option<Bit>,
    /// The timer that `timer2_receives` and `timer2_sends` choose: its entry in [`Bus::overflows`], below 8.
    pub timer2: usize,
    /// The input.
    pub rxd: Bit,
    /// The output.
    pub txd: Bit,
    /// The number of the interrupt.
    pub interrupt: u8,
    /// Clocks of the oscillator for a bit in mode 0: 12 in the original.
    /// [`Config::clocks_per_cycle`](crate::Config::clocks_per_cycle) does not change it, see [Clocks](super#clocks).
    pub clocks_per_mode_0_bit: u32,
    /// The same for the clock that gives the baud rate in mode 2, of which a bit has 16 with `SMOD` and 32 without: 2 in
    /// the original.
    pub clocks_per_mode_2_pulse: u32,
}

impl Default for UartConfig {
    fn default() -> Self {
        UartConfig {
            control: sfr::SCON,
            data: sfr::SBUF,
            double_rate: Bit { address: sfr::PCON, bit: 7 },
            timer: 1,
            timer2_receives: Some(Bit { address: sfr::T2CON, bit: 5 }),
            timer2_sends: Some(Bit { address: sfr::T2CON, bit: 4 }),
            timer2: 2,
            rxd: pins::RXD,
            txd: pins::TXD,
            interrupt: 4,
            clocks_per_mode_0_bit: MACHINE_CYCLE,
            clocks_per_mode_2_pulse: STATE,
        }
    }
}

/// A byte on the line and the ninth bit that modes 2 and 3 send with it.
#[derive(Clone, Copy, Debug)]
struct Frame {
    byte: u8,
    ninth: bool,
}

#[derive(Clone, Copy, Debug)]
struct Transfer {
    frame: Frame,
    /// What it still has to count until the line is free.
    left: u32,
}

impl Uart {
    /// A serial port at another place than that of the 8052.
    ///
    /// # Panics
    ///
    /// If `config` has a register below 0x80, a bit or a timer above 7, an interrupt above 31 or a bit of 0 clocks.
    pub fn new(config: UartConfig) -> Self {
        let bits =
            [Some(config.double_rate), Some(config.rxd), Some(config.txd), config.timer2_receives, config.timer2_sends];
        let bits: Vec<_> = bits.into_iter().flatten().collect();
        check(&[config.control, config.data], &bits, &[config.timer, config.timer2], &[config.interrupt]);
        check_clocks(&[config.clocks_per_mode_0_bit, config.clocks_per_mode_2_pulse]);
        Uart { config, ..Uart::default() }
    }

    /// The bytes that the program has sent. A byte is there when `TI` rises.
    pub fn sent(&self) -> &[u8] {
        &self.sent
    }

    /// The ninth bit of each byte in [`Uart::sent`], `TB8` in modes 2 and 3. False in the other modes.
    pub fn sent_ninth(&self) -> &[bool] {
        &self.sent_ninth
    }

    /// Lets the other side send `bytes`, one after the other without a pause. The first one starts as soon as the program
    /// has its receiver on. In mode 0, where the program gives the clock, they are what it reads.
    pub fn receive(&mut self, bytes: impl AsRef<[u8]>) {
        self.receive_with_ninth(bytes, false);
    }

    /// As [`Uart::receive`], with this ninth bit in modes 2 and 3.
    pub fn receive_with_ninth(&mut self, bytes: impl AsRef<[u8]>, ninth: bool) {
        self.input.extend(bytes.as_ref().iter().map(|&byte| Frame { byte, ninth }));
    }

    /// How many bytes were lost because `RI` was still 1 when they were complete.
    pub fn lost(&self) -> usize {
        self.lost
    }

    /// One count of the receiver.
    fn receive_pulse(&mut self, mode: u8, bus: &mut Bus) {
        if let Some(Transfer { frame, left }) = &mut self.reception {
            let frame = *frame;
            *left -= 1;
            let left = *left;
            if left == 0 {
                self.reception = None;
            }
            // The flag rises in the middle of the stop bit.
            if left == if mode == 0 { 0 } else { BIT / 2 } {
                self.complete(frame, mode, bus);
            }
        }
        let control = bus.sfr[self.config.control];
        if self.reception.is_some() || control & RECEIVER_ON == 0 {
            return;
        }
        self.reception = if mode != 0 {
            let bits = if mode == 1 { 10 } else { 11 };
            self.input.pop_front().map(|frame| Transfer { frame, left: bits * BIT })
        } else if control & RECEIVED == 0 {
            // Nobody pulls the line low after the last byte. This is the first of ten bit times.
            let frame = self.input.pop_front().unwrap_or(Frame { byte: 0xff, ninth: false });
            Some(Transfer { frame, left: 9 })
        } else {
            None
        };
        if self.reception.is_some() && holds_low(self.config.rxd, bus) {
            bus.fail("the serial port receives, but the latch of RXD is 0");
        }
    }

    fn complete(&mut self, frame: Frame, mode: u8, bus: &mut Bus) {
        let control = &mut bus.sfr[self.config.control];
        if mode != 0 {
            // In mode 1 the stop bit has the place of the ninth bit.
            let ninth = frame.ninth || mode == 1;
            if *control & ONLY_ADDRESSES != 0 && !ninth {
                return;
            }
            if *control & RECEIVED != 0 {
                self.lost += 1;
                return;
            }
            *control = *control & !NINTH_RECEIVED | if ninth { NINTH_RECEIVED } else { 0 };
        }
        *control |= RECEIVED;
        bus.sfr[self.config.data] = frame.byte;
    }
}

/// Whether the program holds a pin low, so that nothing else can use it.
fn holds_low(pin: Bit, bus: &Bus) -> bool {
    bus.pins.latch(pin.address) >> pin.bit & 1 == 0
}

impl Device for Uart {
    fn reset(&mut self, _: &mut Bus) {
        *self = Uart {
            sent: std::mem::take(&mut self.sent),
            sent_ninth: std::mem::take(&mut self.sent_ninth),
            input: std::mem::take(&mut self.input),
            lost: self.lost,
            ..Uart::new(self.config)
        };
    }

    fn read_sfr(&mut self, address: u8, _: bool, bus: &mut Bus) -> Option<u8> {
        [self.config.control, self.config.data].contains(&address).then(|| bus.sfr[address])
    }

    fn write_sfr(&mut self, address: u8, value: u8, bus: &mut Bus) -> bool {
        if address == self.config.control {
            bus.sfr[address] = value;
            return true;
        }
        if address != self.config.data {
            return false;
        }
        if let Some(Transfer { frame, .. }) = self.transmission {
            let byte = frame.byte;
            bus.fail(format!("the program writes {value:#04x} to SBUF while {byte:#04x} is still being sent"));
        }
        if holds_low(self.config.txd, bus) {
            bus.fail("the serial port sends, but the latch of TXD is 0");
        }
        let control = bus.sfr[self.config.control];
        let (ninth, left) = if control >> 6 < 2 { (false, 10) } else { (control & NINTH_TO_SEND != 0, 11) };
        self.transmission = Some(Transfer { frame: Frame { byte: value, ninth }, left });
        true
    }

    fn advance(&mut self, clocks: u32, bus: &mut Bus) {
        let mode = bus.sfr[self.config.control] >> 6;
        let mode_0_bits = divide(&mut self.mode_0_phase, self.config.clocks_per_mode_0_bit, clocks);
        let mode_2_pulses = divide(&mut self.mode_2_phase, self.config.clocks_per_mode_2_pulse, clocks);
        let (bits, pulses) = if mode == 0 {
            (mode_0_bits, mode_0_bits)
        } else {
            let source = if mode == 2 { mode_2_pulses } else { bus.overflows[self.config.timer] };
            let by = if bus.sfr.bit(self.config.double_rate) { 1 } else { 2 };
            let divided = divide(&mut self.half_phase, by, source);
            let pulses = |chosen: Option<Bit>| match chosen {
                Some(bit) if mode != 2 && bus.sfr.bit(bit) => bus.overflows[self.config.timer2],
                _ => divided,
            };
            let bits = divide(&mut self.bit_phase, BIT, pulses(self.config.timer2_sends));
            (bits, pulses(self.config.timer2_receives))
        };

        if let Some(Transfer { frame, left }) = &mut self.transmission {
            *left = left.saturating_sub(bits);
            if *left == 0 {
                self.sent.push(frame.byte);
                self.sent_ninth.push(frame.ninth);
                self.transmission = None;
                bus.sfr[self.config.control] |= SENT;
            }
        }
        for _ in 0..pulses {
            self.receive_pulse(mode, bus);
        }
    }

    fn interrupts(&self, bus: &Bus) -> u32 {
        let requests = bus.sfr[self.config.control] & (SENT | RECEIVED) != 0 && !in_power_down(bus);
        u32::from(requests) << self.config.interrupt
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::peripherals::{Bench, Timer2, Timer2Config, Timers};
    use crate::sfr::{PCON, RCAP2H, RCAP2L, SBUF, SCON, T2CON, TCON, TH1, TH2, TL2, TMOD};
    use crate::{Config, Machine};

    const RI: u8 = 0x01;
    const TI: u8 = 0x02;
    const RB8: u8 = 0x04;
    const TB8: u8 = 0x08;
    const REN: u8 = 0x10;
    const SM2: u8 = 0x20;
    const MODES: [u8; 4] = [0x00, 0x40, 0x80, 0xc0];
    const SMOD: u8 = 0x80;

    /// A machine in which timer 1 overflows once in each advance, with these values in PCON and SCON.
    fn machine(pcon: u8, scon: u8) -> Machine<Uart> {
        let mut machine = Machine::new(Config::default(), Uart::default());
        machine.bus.overflows[1] = 1;
        machine.program_writes(PCON, pcon);
        machine.program_writes(SCON, scon);
        machine
    }

    /// The advances of `clocks` until a bit of `mask` rises in SCON.
    fn until<D: Device>(machine: &mut Machine<D>, clocks: u32, mask: u8) -> u32 {
        (1..100_000)
            .find(|_| {
                machine.pass_clocks(clocks);
                machine.bus.sfr[SCON] & mask != 0
            })
            .expect("the bit never rises")
    }

    #[test]
    fn ti_rises_with_the_tenth_or_eleventh_bit() {
        for (mode, smod, overflows) in [(1, SMOD, 160), (1, 0, 320), (3, SMOD, 176), (3, 0, 352)] {
            let mut machine = machine(smod, MODES[mode]);
            machine.program_writes(SBUF, b'x');
            assert_eq!(until(&mut machine, 12, TI), overflows, "mode {mode}, SMOD {smod:#x}");
            assert_eq!((machine.device.sent(), machine.requests()), (&b"x"[..], 1 << 4));
            machine.enter_handler(4);
            assert_eq!(machine.requests(), 1 << 4, "only the program clears the flag");
        }
    }

    #[test]
    fn mode_2_takes_its_rate_from_the_oscillator() {
        for (smod, clocks) in [(0, 11 * 64), (SMOD, 11 * 32)] {
            let mut machine = machine(smod, MODES[2]);
            // RCLK and TCLK have no meaning here.
            machine.bus.sfr[T2CON] = 0x30;
            machine.program_writes(SBUF, b'x');
            assert_eq!(until(&mut machine, 1, TI), clocks);
        }
    }

    #[test]
    fn mode_0_sends_in_ten_machine_cycles() {
        let mut machine = machine(0, MODES[0]);
        machine.program_writes(SBUF, b'x');
        assert_eq!(until(&mut machine, 12, TI), 10);
        assert_eq!(machine.device.sent(), b"x");
    }

    #[test]
    fn a_chip_can_have_its_own_clocks_in_modes_0_and_2() {
        let config = UartConfig { clocks_per_mode_0_bit: 5, clocks_per_mode_2_pulse: 3, ..UartConfig::default() };
        for (scon, smod, flag, clocks) in [
            (MODES[0], 0, TI, 10 * 5),
            (MODES[0] | REN, 0, RI, 10 * 5),
            (MODES[2], 0, TI, 11 * 32 * 3),
            (MODES[2], SMOD, TI, 11 * 16 * 3),
        ] {
            let mut machine = Machine::new(Config::default(), Uart::new(config));
            machine.program_writes(PCON, smod);
            machine.program_writes(SCON, scon);
            if flag == TI {
                machine.program_writes(SBUF, 1);
            }
            assert_eq!(until(&mut machine, 1, flag), clocks, "SCON {scon:#x}, PCON {smod:#x}");
        }
    }

    /// The bits keep to the divider, which does not know when the program writes.
    #[test]
    fn a_byte_waits_for_the_next_bit_time() {
        let mut machine = machine(SMOD, MODES[1]);
        machine.pass_cycles(5);
        machine.program_writes(SBUF, 1);
        assert_eq!(until(&mut machine, 12, TI), 155);
        machine.pass_cycles(3);
        machine.program_writes(SCON, MODES[1]);
        machine.program_writes(SBUF, 2);
        assert_eq!(until(&mut machine, 12, TI), 157);
        assert_eq!(machine.device.sent(), [1, 2]);
    }

    #[test]
    fn the_timers_give_the_rate() {
        let bits_at_9600_baud = |bits: u32| bits * 11_059_200 / 9600 / 12;
        let mut machine = Machine::new(Config::default(), (Timers::default(), Uart::default()));
        for (address, value) in [(SCON, MODES[1]), (TMOD, 0x20), (TH1, 0xfd), (TCON, 0x40), (SBUF, 1)] {
            machine.program_writes(address, value);
        }
        until(&mut machine, 12, TI);
        machine.program_writes(SCON, MODES[1]);
        machine.program_writes(SBUF, 2);
        assert_eq!(until(&mut machine, 12, TI), bits_at_9600_baud(10));

        let mut machine = Machine::new(Config::default(), (Timer2::default(), Uart::default()));
        for (address, value) in [(SCON, MODES[1]), (RCAP2H, 0xff), (RCAP2L, 0xdc), (T2CON, 0x34), (SBUF, 1)] {
            machine.program_writes(address, value);
        }
        until(&mut machine, 12, TI);
        machine.program_writes(SCON, MODES[1]);
        machine.program_writes(SBUF, 2);
        assert_eq!(until(&mut machine, 12, TI), bits_at_9600_baud(10));
    }

    #[test]
    fn timer_2_can_clock_one_direction_alone() {
        for (t2con, sent, received) in [(0x10, 80, 153), (0x20, 160, 77)] {
            let mut machine = machine(SMOD, MODES[1] | REN);
            machine.bus.overflows[2] = 2;
            machine.program_writes(T2CON, t2con);
            machine.device.receive([7]);
            machine.program_writes(SBUF, 1);
            let (first, second) =
                (until(&mut machine, 12, TI | RI), until(&mut machine, 12, if sent < received { RI } else { TI }));
            assert_eq!((first, first + second), (sent.min(received), sent.max(received)), "T2CON {t2con:#x}");
        }
    }

    #[test]
    fn timer_2_can_have_another_number() {
        let timer2 = Timer2::new(Timer2Config { number: 5, ..Timer2Config::default() });
        let uart = Uart::new(UartConfig { timer2: 5, ..UartConfig::default() });
        let mut machine = Machine::new(Config::default(), (timer2, uart));
        // An overflow every 12 clocks.
        for (address, value) in [(SCON, MODES[1] | REN), (RCAP2H, 0xff), (RCAP2L, 0xfa), (TH2, 0xff), (TL2, 0xfa)] {
            machine.program_writes(address, value);
        }
        machine.program_writes(T2CON, 0x34);
        machine.device.1.receive([1]);
        machine.program_writes(SBUF, 1);
        assert_eq!((until(&mut machine, 12, RI), until(&mut machine, 12, TI)), (153, 7));
    }

    #[test]
    fn the_ninth_bit_goes_out_with_its_byte() {
        let mut machine = machine(SMOD, MODES[3]);
        for (byte, ninth) in [(1, TB8), (2, 0)] {
            machine.program_writes(SCON, MODES[3] | ninth);
            machine.program_writes(SBUF, byte);
            // The transmitter has taken the bit with the byte.
            machine.program_writes(SCON, MODES[3]);
            until(&mut machine, 12, TI);
        }
        assert_eq!((machine.device.sent(), machine.device.sent_ninth()), (&[1, 2][..], &[true, false][..]));
    }

    #[test]
    fn ri_rises_in_the_middle_of_the_stop_bit() {
        for (mode, first, frame) in [(1, 1 + 152, 160), (3, 1 + 168, 176)] {
            let mut machine = machine(SMOD, MODES[mode] | REN);
            machine.device.receive("ab");
            assert_eq!(until(&mut machine, 12, RI), first);
            assert_eq!((machine.program_reads(SBUF), machine.requests()), (b'a', 1 << 4));
            machine.program_writes(SCON, MODES[mode] | REN);
            assert_eq!(until(&mut machine, 12, RI), frame);
            assert_eq!((machine.program_reads(SBUF), machine.device.lost()), (b'b', 0));
        }
    }

    #[test]
    fn input_waits_until_the_receiver_is_on() {
        let mut machine = machine(SMOD, MODES[1]);
        machine.device.receive([1]);
        machine.pass_cycles(1000);
        machine.program_writes(SCON, MODES[1] | REN);
        assert_eq!(until(&mut machine, 12, RI), 153);
        assert_eq!(machine.program_reads(SBUF), 1);
    }

    #[test]
    fn a_byte_that_finds_ri_set_is_lost() {
        let mut machine = machine(SMOD, MODES[1] | REN);
        machine.device.receive([1, 2, 3]);
        machine.pass_cycles(153 + 160);
        assert_eq!((machine.program_reads(SBUF), machine.device.lost()), (1, 1));
        machine.program_writes(SCON, MODES[1] | REN);
        machine.pass_cycles(160);
        assert_eq!((machine.program_reads(SBUF), machine.device.lost()), (3, 1));
    }

    #[test]
    fn rb8_is_the_ninth_bit_or_the_stop_bit() {
        for (mode, ninth, rb8) in [(1, false, RB8), (2, true, RB8), (2, false, 0), (3, true, RB8), (3, false, 0)] {
            let mut machine = machine(SMOD, MODES[mode] | REN | if rb8 == 0 { RB8 } else { 0 });
            machine.device.receive_with_ninth([1], ninth);
            until(&mut machine, 12, RI);
            assert_eq!(machine.bus.sfr[SCON], MODES[mode] | REN | RI | rb8, "mode {mode}, ninth bit {ninth}");
        }
    }

    #[test]
    fn sm2_lets_only_addresses_through() {
        let mut machine = machine(SMOD, MODES[3] | REN | SM2);
        machine.device.receive([1, 2]);
        machine.device.receive_with_ninth([3], true);
        assert_eq!(until(&mut machine, 12, RI), 1 + 2 * 176 + 168);
        assert_eq!((machine.program_reads(SBUF), machine.device.lost()), (3, 0));
    }

    #[test]
    fn in_mode_0_the_program_fetches_each_byte() {
        let mut machine = machine(0, MODES[0]);
        machine.device.receive([5]);
        machine.pass_cycles(100);
        assert_eq!(machine.requests(), 0);
        for expected in [5, 0xff] {
            machine.program_writes(SCON, REN);
            assert_eq!(until(&mut machine, 12, RI), 10);
            assert_eq!(machine.program_reads(SBUF), expected, "nobody pulls the line low after the last byte");
            machine.pass_cycles(100);
            assert_eq!(machine.bus.sfr[SCON], REN | RI);
        }
    }

    #[test]
    fn sbuf_is_two_registers() {
        let mut machine = machine(SMOD, MODES[1] | REN);
        machine.device.receive([1]);
        until(&mut machine, 12, RI);
        machine.program_writes(SBUF, 2);
        assert_eq!(machine.program_reads(SBUF), 1);
    }

    #[test]
    fn a_program_that_does_not_wait_for_ti_is_wrong() {
        let mut machine = machine(SMOD, MODES[1]);
        machine.program_writes(SBUF, 1);
        machine.pass_cycles(159);
        assert_eq!(machine.bus.failure, None);
        machine.program_writes(SBUF, 2);
        assert_eq!(
            machine.bus.failure.as_deref(),
            Some("the program writes 0x02 to SBUF while 0x01 is still being sent")
        );
    }

    #[test]
    fn a_latch_that_holds_the_pin_low_is_wrong() {
        let mut machine = machine(SMOD, MODES[1] | REN);
        machine.bus.pins.set_latch(sfr::P3, 0xfd);
        machine.program_writes(SBUF, 1);
        assert_eq!(machine.bus.failure.take().as_deref(), Some("the serial port sends, but the latch of TXD is 0"));
        machine.bus.pins.set_latch(sfr::P3, 0xfe);
        machine.device.receive([1]);
        machine.pass_cycles(1);
        assert_eq!(machine.bus.failure.take().as_deref(), Some("the serial port receives, but the latch of RXD is 0"));
    }

    #[test]
    fn a_reset_ends_the_transfers_and_keeps_what_the_test_sees() {
        let mut machine = machine(SMOD, MODES[1] | REN);
        machine.program_writes(SBUF, 1);
        until(&mut machine, 12, TI);
        machine.program_writes(SBUF, 2);
        machine.device.receive([3, 4]);
        machine.pass_cycles(20);
        machine.reset();
        machine.program_writes(PCON, SMOD);
        machine.program_writes(SCON, MODES[1] | REN);
        machine.program_writes(SBUF, 5);
        machine.pass_cycles(160);
        assert_eq!(machine.program_reads(SBUF), 4);
        assert_eq!(machine.device.sent(), [1, 5]);
    }

    #[test]
    fn a_long_advance_is_as_exact_as_many_short_ones() {
        let run = |mode: usize, steps: &[u32]| {
            let mut machine = Machine::new(Config::default(), (Timer2::default(), Uart::default()));
            for (address, value) in
                [(PCON, SMOD), (SCON, MODES[mode] | REN), (RCAP2H, 0xff), (RCAP2L, 0xff), (TH2, 0xff), (TL2, 0xff)]
            {
                machine.program_writes(address, value);
            }
            machine.program_writes(T2CON, 0x34);
            machine.device.1.receive([1, 2, 3, 4]);
            machine.program_writes(SBUF, 1);
            let mut flags = Vec::new();
            for clocks in steps.iter().cycle() {
                machine.pass_clocks(*clocks);
                if machine.bus.clock % 48 == 0 {
                    flags.push(machine.bus.sfr[SCON]);
                }
                if machine.bus.clock == 4800 {
                    break;
                }
            }
            (flags, machine.device.1.sent().to_vec(), machine.device.1.lost(), machine.bus.sfr[SBUF])
        };
        for mode in 0..4 {
            let expected = run(mode, &[48]);
            assert_eq!(expected.1, [1]);
            for steps in [&[12][..], &[1], &[12, 24, 12], &[16]] {
                assert_eq!(run(mode, steps), expected, "mode {mode}, steps {steps:?}");
            }
        }
    }

    #[test]
    fn a_chip_can_have_two_of_them() {
        const SCON1: u8 = 0xc0;
        const SBUF1: u8 = 0xc1;
        let second = Uart::new(UartConfig {
            control: SCON1,
            data: SBUF1,
            double_rate: Bit { address: 0xd8, bit: 7 },
            timer: 3,
            timer2_receives: None,
            timer2_sends: None,
            interrupt: 7,
            ..UartConfig::default()
        });
        let mut machine = Machine::new(Config::default(), (Uart::default(), second));
        machine.bus.overflows[1] = 1;
        machine.bus.overflows[3] = 2;
        for (address, value) in [(PCON, SMOD), (0xd8, 0x80), (SCON, MODES[1] | REN), (SCON1, MODES[1] | REN)] {
            machine.program_writes(address, value);
        }
        machine.device.0.receive("a");
        machine.device.1.receive("b");
        machine.program_writes(SBUF, b'x');
        machine.program_writes(SBUF1, b'y');
        machine.pass_cycles(80);
        assert_eq!((machine.device.0.sent(), machine.device.1.sent()), (&b""[..], &b"y"[..]));
        assert_eq!((machine.requests(), machine.program_reads(SBUF1)), (1 << 7, b'b'));
        machine.pass_cycles(80);
        assert_eq!((machine.device.0.sent(), machine.device.1.sent()), (&b"x"[..], &b"y"[..]));
        assert_eq!((machine.requests(), machine.program_reads(SBUF)), (1 << 7 | 1 << 4, b'a'));
    }
}
