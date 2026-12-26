use super::{ExternalInterrupt, Ports, Timer2, Timers, Uart};
use crate::{Bus, Device};

/// All peripherals of the 8052, each at its usual place.
///
/// ```
/// use mcs51_emu::{Config, Image, Machine, peripherals::Standard8052, pins};
/// use std::time::Duration;
///
/// let mut machine = Machine::new(Config::default(), Standard8052::default());
/// machine.load(&Image::from_binary(0, &[
///     0x75, 0x98, 0x80, // mov SCON, #0x80 ; mode 2
///     0x20, 0xb2, 0xfd, // jb P3.2, .      ; wait for a low level
///     0x75, 0x99, 0x21, // mov SBUF, #'!'
///     0x80, 0xfe, //       sjmp .
/// ]));
/// machine.run_for(Duration::from_millis(1))?;
/// assert_eq!(machine.device.uart.sent(), b"");
///
/// machine.bus.pins.drive(pins::INT0, false);
/// machine.run_for(Duration::from_millis(1))?;
/// assert_eq!(machine.device.uart.sent(), b"!");
/// # Ok::<(), mcs51_emu::Fault>(())
/// ```
#[derive(Clone, Debug)]
pub struct Standard8052 {
    /// P0 to P3.
    pub ports: Ports,
    /// The external interrupt of P3.2.
    pub int0: ExternalInterrupt,
    /// The external interrupt of P3.3.
    pub int1: ExternalInterrupt,
    /// Timers 0 and 1.
    pub timers: Timers,
    /// Timer 2.
    pub timer2: Timer2,
    /// The serial port.
    pub uart: Uart,
}

impl Default for Standard8052 {
    fn default() -> Self {
        Standard8052 {
            ports: Ports::default(),
            int0: ExternalInterrupt::int0(),
            int1: ExternalInterrupt::int1(),
            timers: Timers::default(),
            timer2: Timer2::default(),
            uart: Uart::default(),
        }
    }
}

impl Standard8052 {
    /// The timers come before the serial port, which uses their overflows.
    fn parts(&mut self) -> impl Device {
        let Standard8052 { ports, int0, int1, timers, timer2, uart } = self;
        ((ports, (int0, int1)), ((timers, timer2), uart))
    }
}

impl Device for Standard8052 {
    fn reset(&mut self, bus: &mut Bus) {
        self.parts().reset(bus);
    }

    fn read_sfr(&mut self, address: u8, latch: bool, bus: &mut Bus) -> Option<u8> {
        self.parts().read_sfr(address, latch, bus)
    }

    fn write_sfr(&mut self, address: u8, value: u8, bus: &mut Bus) -> bool {
        self.parts().write_sfr(address, value, bus)
    }

    fn advance(&mut self, clocks: u32, bus: &mut Bus) {
        self.parts().advance(clocks, bus);
    }

    fn interrupts(&self, bus: &Bus) -> u32 {
        let Standard8052 { ports, int0, int1, timers, timer2, uart } = self;
        let external = int0.interrupts(bus) | int1.interrupts(bus);
        let timers = timers.interrupts(bus) | timer2.interrupts(bus);
        ports.interrupts(bus) | external | timers | uart.interrupts(bus)
    }

    fn enter_interrupt(&mut self, number: u8, bus: &mut Bus) {
        self.parts().enter_interrupt(number, bus);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::peripherals::{Bench, Timer2Config, TimersConfig, UartConfig};
    use crate::{Access, Config, Image, Machine, Recorder, pins, sfr};

    fn machine(program: &[(usize, &[u8])]) -> Machine<Standard8052> {
        let mut machine = Machine::new(Config::default(), Standard8052::default());
        for (address, bytes) in program {
            machine.load(&Image::from_binary(*address, bytes));
        }
        machine
    }

    #[test]
    fn a_timer_interrupt_comes_with_the_period_of_the_timer() {
        let mut machine = machine(&[
            (0x00, &[0x02, 0x00, 0x30]), // ljmp 0x30
            (0x0b, &[0xb2, 0x90, 0x00]), // cpl P1.0 ; nop
            (0x0e, &[0x32]),             // reti
            (0x30, &[0x75, 0x89, 0x02]), // mov TMOD, #2
            (0x33, &[0x75, 0x8c, 0x9c]), // mov TH0, #-100
            (0x36, &[0x75, 0x8a, 0x9c]), // mov TL0, #-100
            (0x39, &[0x75, 0xa8, 0x82]), // mov IE, #0x82
            (0x3c, &[0xd2, 0x8c]),       // setb TR0
            (0x3e, &[0x80, 0xfe]),       // sjmp .
        ]);
        let mut toggles = Vec::new();
        for _ in 0..500 {
            let before = machine.bus.pins.latch(sfr::P1);
            machine.step().unwrap();
            if machine.bus.pins.latch(sfr::P1) != before {
                toggles.push(machine.bus.clock / 12);
            }
        }
        // The timer starts after 11 machine cycles. Its handler is 2 cycles away and does `cpl` in the next one. With all
        // its 6 cycles, the overflow is always at the end of an `sjmp`.
        let expected: Vec<_> = (1..=9).map(|overflow| 11 + 100 * overflow + 3).collect();
        assert_eq!(toggles, expected);
    }

    #[test]
    fn the_serial_port_works_by_interrupts() {
        let mut machine = machine(&[
            (0x00, &[0x02, 0x00, 0x30]), //       ljmp 0x30
            (0x23, &[0x10, 0x98, 0x03]), //       jbc RI, next
            (0x26, &[0xc2, 0x99, 0x32]), //       clr TI ; reti
            (0x29, &[0xe5, 0x99, 0x04]), // next: mov a, SBUF ; inc a
            (0x2c, &[0xf5, 0x99, 0x32]), //       mov SBUF, a ; reti
            (0x30, &[0x75, 0x98, 0x90]), //       mov SCON, #0x90 ; mode 2, receiver on
            (0x33, &[0x75, 0xa8, 0x90]), //       mov IE, #0x90
            (0x36, &[0x43, 0x87, 0x01]), //       orl PCON, #1
            (0x39, &[0x80, 0xfb]),       //       sjmp 0x36
        ]);
        for byte in *b"HAL" {
            machine.device.uart.receive([byte]);
            machine.run_for(Duration::from_micros(150)).unwrap();
        }
        assert_eq!((machine.device.uart.sent(), machine.device.uart.lost()), (&b"IBM"[..], 0));
    }

    /// Everything happens in the same machine cycle as in the original.
    #[test]
    fn a_chip_with_6_clocks_in_a_machine_cycle_takes_half_the_time() {
        let run = |clocks_per_cycle, chip: Standard8052, scon: u8, t2con: u8| -> Vec<Access> {
            let config = Config { clocks_per_cycle, ..Config::default() };
            let mut machine = Machine::new(config, Recorder::new(chip));
            machine.load(&Image::from_binary(
                0,
                &[
                    0x75, 0x89, 0x21, //       mov TMOD, #0x21
                    0x75, 0x8d, 0xfd, //       mov TH1, #0xfd
                    0x75, 0xcb, 0xff, //       mov RCAP2H, #0xff
                    0x75, 0xca, 0xf1, //       mov RCAP2L, #0xf1
                    0x75, 0xc8, t2con, //      mov T2CON, #t2con
                    0x75, 0x88, 0x50, //       mov TCON, #0x50
                    0x75, 0x98, scon, //       mov SCON, #scon
                    0x75, 0x99, 0x11, // next: mov SBUF, #0x11
                    0xe5, 0x8a, //       wait: mov a, TL0
                    0xe5, 0x8b, //             mov a, TL1
                    0xe5, 0xcc, //             mov a, TL2
                    0xe5, 0x98, //             mov a, SCON
                    0x30, 0x99, 0xf5, //       jnb TI, wait
                    0x75, 0x98, scon, //       mov SCON, #scon
                    0x80, 0xed, //             sjmp next
                ],
            ));
            machine.device.inner.uart.receive([0x22; 100]);
            machine.run_until(Duration::from_secs(1), |machine| machine.device.inner.uart.sent().len() == 5).unwrap();
            machine.device.accesses().to_vec()
        };
        for mode in [0x10, 0x50, 0x90, 0xd0] {
            for t2con in [0x04, 0x34] {
                let chip = Standard8052 {
                    timers: Timers::new(TimersConfig { clocks_per_count: [6; 2], ..Default::default() }),
                    timer2: Timer2::new(Timer2Config {
                        clocks_per_count: 6,
                        clocks_per_baud_count: 1,
                        ..Default::default()
                    }),
                    uart: Uart::new(UartConfig {
                        clocks_per_mode_0_bit: 6,
                        clocks_per_mode_2_pulse: 1,
                        ..Default::default()
                    }),
                    ..Default::default()
                };
                let mut original = run(12, Standard8052::default(), mode, t2con);
                for access in &mut original {
                    access.clock /= 2;
                }
                assert!(original.len() > 50);
                let faster = run(6, chip, mode, t2con);
                let difference = faster.iter().zip(&original).find(|(faster, original)| faster != original);
                assert_eq!(difference, None, "SCON {mode:#x}, T2CON {t2con:#x}");
                assert_eq!(faster.len(), original.len());
            }
        }
    }

    #[test]
    fn each_part_asks_for_its_interrupt() {
        let mut machine = machine(&[]);
        machine.bus.pins.drive(pins::INT0, false);
        machine.pass_cycles(1);
        assert_eq!(machine.requests(), 1 << 0);
        machine.bus.pins.drive(pins::INT1, false);
        machine.pass_cycles(1);
        for (address, flag, number) in
            [(sfr::TCON, 0x20, 1), (sfr::TCON, 0x80, 3), (sfr::SCON, 0x01, 4), (sfr::T2CON, 0x80, 5)]
        {
            let before = machine.requests();
            machine.bus.sfr[address] |= flag;
            assert_eq!(machine.requests(), before | 1 << number);
        }
        assert_eq!(machine.requests(), 0b11_1111);
        for number in 0..6 {
            machine.enter_handler(number);
        }
        assert_eq!(machine.requests(), 0b11_0101, "hardware clears the flags of the timers");
    }

    #[test]
    fn it_answers_for_its_registers_and_no_others() {
        use sfr::*;
        let own = [P0, TCON, TMOD, TL0, TL1, TH0, TH1, P1, SCON, SBUF, P2, P3, T2CON, RCAP2L, RCAP2H, TL2, TH2];
        let mut machine = machine(&[]);
        let Machine { bus, device, .. } = &mut machine;
        for address in 0x80..=0xff {
            let owned = own.contains(&address);
            assert_eq!(device.write_sfr(address, 0x55, bus), owned, "write {address:#x}");
            for latch in [false, true] {
                let value = if address == SBUF { 0 } else { 0x55 };
                assert_eq!(device.read_sfr(address, latch, bus), owned.then_some(value), "read {address:#x}");
            }
        }
    }

    /// The oscillator that they need stands still.
    #[test]
    fn only_an_external_interrupt_ends_power_down() {
        let mut machine = machine(&[]);
        machine.bus.sfr[sfr::TCON] = 0xa0;
        machine.bus.sfr[sfr::SCON] = 0x03;
        machine.bus.sfr[sfr::T2CON] = 0xc0;
        machine.bus.sfr[sfr::PCON] = 0x02;
        assert_eq!(machine.requests(), 0);
        machine.bus.pins.drive(pins::INT0, false);
        assert_eq!(machine.requests(), 1);
    }

    #[test]
    fn a_reset_reaches_every_part() {
        let mut machine = machine(&[]);
        machine.program_writes(sfr::P1, 0);
        machine.program_writes(sfr::SBUF, 1);
        machine.reset();
        machine.program_writes(sfr::SBUF, 2);
        assert_eq!((machine.bus.pins.latch(sfr::P1), &machine.bus.failure), (0xff, &None));
    }
}
