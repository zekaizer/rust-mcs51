//! The peripherals of the 8051 and the 8052.
//!
//! [`Standard8052`] has them all, and a chip adds its own parts to it as a pair: `(Standard8052::default(), Radio::new())`.
//!
//! # Parts of a chip
//!
//! Each part is a [`Device`](crate::Device) that works alone. Its `Config` says where it is in the chip: the addresses of
//! its registers, its pins, the number of its interrupt. The default is the place in the 8052, so a chip that has one
//! twice names only what is different.
//!
//! No part knows another one. What they share is on the [`Bus`]:
//!
//! - [`Bus::sfr`]: the registers. `TCON` serves the timers and the external interrupts, `T2CON` timer 2 and the serial
//!   port.
//! - [`Bus::pins`]: the levels on the pins. [`Ports`] puts out what the program writes, a test or a model of something
//!   outside pulls pins low, and the timers and external interrupts watch them.
//! - [`Bus::overflows`]: how often each timer has overflowed. The serial port divides it to its baud rate.
//!
//! So a chip that has something else in the place of one part leaves that part out and puts its own there. This one has a
//! baud rate generator instead of timer 1:
//!
//! ```
//! use mcs51_emu::peripherals::{Ports, Uart};
//! use mcs51_emu::{Bus, Config, Device, Image, Machine};
//! use std::time::Duration;
//!
//! /// Overflows every `256 - BRL` clocks.
//! #[derive(Default)]
//! struct BaudRateGenerator {
//!     count: u32,
//! }
//!
//! const BRL: u8 = 0x9a;
//!
//! impl Device for BaudRateGenerator {
//!     fn advance(&mut self, clocks: u32, bus: &mut Bus) {
//!         let period = 256 - u32::from(bus.sfr[BRL]);
//!         self.count += clocks;
//!         bus.overflows[1] = self.count / period;
//!         self.count %= period;
//!     }
//! }
//!
//! // The generator stands before the serial port, which uses the overflows of the same moment.
//! let chip = (Ports::default(), (BaudRateGenerator::default(), Uart::default()));
//! let mut machine = Machine::new(Config::default(), chip);
//! machine.load(&Image::from_binary(0, &[
//!     0x75, 0x9a, 0xd9, // mov BRL, #0xd9 ; 12 MHz / 39 / 32 = 9615 baud
//!     0x75, 0x98, 0x40, // mov SCON, #0x40
//!     0x75, 0x99, 0x41, // mov SBUF, #'A'
//!     0x80, 0xfe, //       sjmp .
//! ]));
//! machine.run_for(Duration::from_millis(2))?;
//!
//! let (_ports, (_generator, uart)) = &machine.device;
//! assert_eq!(uart.sent(), b"A");
//! # Ok::<(), mcs51_emu::Fault>(())
//! ```
//!
//! # Clocks
//!
//! [`Config::clocks_per_cycle`](crate::Config::clocks_per_cycle) is the speed of the processor alone. The timers and the
//! serial port count the clocks of the oscillator by themselves, and their configuration says how many make one count:
//! many chips with a faster processor leave that at the 12 clocks of the original. A chip in which everything is faster
//! sets both. This one is an 8052 with 6 clocks in a machine cycle:
//!
//! ```
//! use mcs51_emu::peripherals::{Standard8052, Timer2, Timer2Config, Timers, TimersConfig, Uart, UartConfig};
//! use mcs51_emu::{Config, Image, Machine};
//! use std::time::Duration;
//!
//! let config = Config { oscillator_hz: 11_059_200, clocks_per_cycle: 6, ..Config::default() };
//! let chip = Standard8052 {
//!     timers: Timers::new(TimersConfig { clocks_per_count: [6; 2], ..Default::default() }),
//!     timer2: Timer2::new(Timer2Config { clocks_per_count: 6, clocks_per_baud_count: 1, ..Default::default() }),
//!     uart: Uart::new(UartConfig { clocks_per_mode_0_bit: 6, clocks_per_mode_2_pulse: 1, ..Default::default() }),
//!     ..Default::default()
//! };
//! let mut machine = Machine::new(config, chip);
//! machine.load(&Image::from_binary(0, &[
//!     0x75, 0x89, 0x20, //       mov TMOD, #0x20
//!     0x75, 0x8d, 0xfd, //       mov TH1, #0xfd ; 9600 baud in the original
//!     0xd2, 0x8e, //             setb TR1
//!     0x75, 0x98, 0x42, //       mov SCON, #0x42 ; mode 1, ready to send
//!     0x30, 0x99, 0xfd, // next: jnb TI, .
//!     0xc2, 0x99, //             clr TI
//!     0x75, 0x99, 0x55, //       mov SBUF, #0x55
//!     0x80, 0xf6, //             sjmp next
//! ]));
//!
//! // At 19200 baud a second has room for 1920 bytes of 10 bits. The last one is still on its way.
//! machine.run_for(Duration::from_secs(1))?;
//! assert_eq!(machine.device.uart.sent().len(), 1919);
//! # Ok::<(), mcs51_emu::Fault>(())
//! ```
//!
//! Where a register chooses the clocks while the program runs, a [`Device`](crate::Device) around the timers makes them
//! anew with [`Timers::new`] or [`Timer2::new`] when the program writes that register, as the counts are on the bus.
//!
//! # Names for the parts
//!
//! Pairs are enough for a few parts. A struct gives them names, so that a test can say `machine.device.radio`. It passes
//! each call on to its parts, which is short with a pair of references:
//!
//! ```
//! use mcs51_emu::peripherals::Standard8052;
//! use mcs51_emu::{Bus, Config, Device, Machine};
//!
//! # #[derive(Default)]
//! # struct Radio;
//! # impl Device for Radio {}
//! #[derive(Default)]
//! struct Chip {
//!     standard: Standard8052,
//!     radio: Radio,
//! }
//!
//! impl Chip {
//!     fn parts(&mut self) -> impl Device {
//!         (&mut self.standard, &mut self.radio)
//!     }
//! }
//!
//! impl Device for Chip {
//!     fn reset(&mut self, bus: &mut Bus) {
//!         self.parts().reset(bus);
//!     }
//!
//!     fn read_xdata(&mut self, address: u16, bus: &mut Bus) -> Option<u8> {
//!         self.parts().read_xdata(address, bus)
//!     }
//!
//!     fn write_xdata(&mut self, address: u16, value: u8, bus: &mut Bus) -> bool {
//!         self.parts().write_xdata(address, value, bus)
//!     }
//!
//!     fn read_sfr(&mut self, address: u8, latch: bool, bus: &mut Bus) -> Option<u8> {
//!         self.parts().read_sfr(address, latch, bus)
//!     }
//!
//!     fn write_sfr(&mut self, address: u8, value: u8, bus: &mut Bus) -> bool {
//!         self.parts().write_sfr(address, value, bus)
//!     }
//!
//!     fn advance(&mut self, clocks: u32, bus: &mut Bus) {
//!         self.parts().advance(clocks, bus);
//!     }
//!
//!     fn interrupts(&self, bus: &Bus) -> u32 {
//!         self.standard.interrupts(bus) | self.radio.interrupts(bus)
//!     }
//!
//!     fn enter_interrupt(&mut self, number: u8, bus: &mut Bus) {
//!         self.parts().enter_interrupt(number, bus);
//!     }
//! }
//!
//! let machine = Machine::new(Config::default(), Chip::default());
//! assert_eq!(machine.device.standard.uart.sent(), b"");
//! ```

mod external_interrupt;
mod ports;
mod standard;
mod timer2;
mod timers;
mod uart;

pub use external_interrupt::{ExternalInterrupt, ExternalInterruptConfig};
pub use ports::Ports;
pub use standard::Standard8052;
pub use timer2::{Timer2, Timer2Config};
pub use timers::{Timers, TimersConfig};
pub use uart::{Uart, UartConfig};

use crate::{Bit, Bus, sfr};

/// Clocks of the oscillator in a machine cycle and in a state of the original, the defaults of what the parts count.
const MACHINE_CYCLE: u32 = 12;
const STATE: u32 = 2;

/// Divides the pulses of a clock by `by`. `rest` keeps those that are not enough for one more.
fn divide(rest: &mut u32, by: u32, pulses: u32) -> u32 {
    let total = *rest + pulses;
    *rest = total % by;
    total / by
}

/// Takes a sample of a pin. True if the pin was high in the sample before, which `sampled` holds, and is low now.
fn falls(sampled: &mut bool, level: bool) -> bool {
    std::mem::replace(sampled, level) && !level
}

/// Whether the oscillator stands still. A part that needs it asks for no interrupt then, as that would wake the processor.
fn in_power_down(bus: &Bus) -> bool {
    bus.sfr[sfr::PCON] & 0x02 != 0
}

/// Refuses the place of a part that no chip can have, when the test makes the part and not later.
fn check(registers: &[u8], bits: &[Bit], timers: &[usize], interrupts: &[u8]) {
    for address in registers.iter().chain(bits.iter().map(|bit| &bit.address)) {
        assert!(*address >= 0x80, "a special function register is at 0x80 or above, not at {address:#04x}");
    }
    for bit in bits {
        assert!(bit.bit < 8, "a register has the bits 0 to 7, not {}", bit.bit);
    }
    for timer in timers {
        assert!(*timer < 8, "the timers are 0 to 7, not {timer}");
    }
    for interrupt in interrupts {
        assert!(*interrupt < 32, "the interrupt {interrupt} is above 31");
    }
}

/// Refuses a part whose time stands still.
fn check_clocks(clocks: &[u32]) {
    assert!(!clocks.contains(&0), "a count or a bit takes at least one clock");
}

/// Plays the processor and lets time pass, for a device alone.
#[cfg(test)]
trait Bench {
    /// Lets machine cycles pass, one [`Device::advance`](crate::Device::advance) for each.
    fn pass_cycles(&mut self, cycles: u32);
    /// One [`Device::advance`](crate::Device::advance).
    fn pass_clocks(&mut self, clocks: u32);
    fn program_writes(&mut self, address: u8, value: u8);
    fn program_reads(&mut self, address: u8) -> u8;
    fn requests(&self) -> u32;
    fn enter_handler(&mut self, number: u8);
}

#[cfg(test)]
impl<D: crate::Device> Bench for crate::Machine<D> {
    fn pass_cycles(&mut self, cycles: u32) {
        for _ in 0..cycles {
            self.pass_clocks(12);
        }
    }

    fn pass_clocks(&mut self, clocks: u32) {
        self.bus.clock += u64::from(clocks);
        self.device.advance(clocks, &mut self.bus);
    }

    fn program_writes(&mut self, address: u8, value: u8) {
        if !self.device.write_sfr(address, value, &mut self.bus) {
            self.bus.sfr[address] = value;
        }
    }

    fn program_reads(&mut self, address: u8) -> u8 {
        self.device.read_sfr(address, false, &mut self.bus).unwrap_or(self.bus.sfr[address])
    }

    fn requests(&self) -> u32 {
        self.device.interrupts(&self.bus)
    }

    fn enter_handler(&mut self, number: u8) {
        self.device.enter_interrupt(number, &mut self.bus);
    }
}

#[cfg(test)]
mod tests {
    use std::panic::{UnwindSafe, catch_unwind};

    use super::*;
    use crate::{Config, Device, Machine, pins};

    #[test]
    fn a_part_at_an_impossible_place_is_refused() {
        fn refuses<T>(make: impl FnOnce() -> T + UnwindSafe) -> bool {
            catch_unwind(|| drop(make())).is_err()
        }
        let (low, wide) = (Bit { address: 0x7f, bit: 0 }, Bit { address: 0x80, bit: 8 });
        assert!(refuses(|| Ports::new([sfr::P1, 0x7f])));
        let int0 = ExternalInterruptConfig { pin: pins::INT0, request: pins::INT0, edge: pins::INT0, interrupt: 0 };
        assert!(!refuses(|| ExternalInterrupt::new(int0)));
        for bit in [low, wide] {
            assert!(refuses(|| ExternalInterrupt::new(ExternalInterruptConfig { pin: bit, ..int0 })));
            assert!(refuses(|| ExternalInterrupt::new(ExternalInterruptConfig { request: bit, ..int0 })));
            assert!(refuses(|| ExternalInterrupt::new(ExternalInterruptConfig { edge: bit, ..int0 })));
            assert!(refuses(|| Timers::new(TimersConfig { inputs: [pins::T0, bit], ..Default::default() })));
            assert!(refuses(|| Timers::new(TimersConfig { gates: [bit, pins::INT1], ..Default::default() })));
            assert!(refuses(|| Timer2::new(Timer2Config { input: bit, ..Default::default() })));
            assert!(refuses(|| Timer2::new(Timer2Config { trigger: bit, ..Default::default() })));
            assert!(refuses(|| Uart::new(UartConfig { double_rate: bit, ..Default::default() })));
            assert!(refuses(|| Uart::new(UartConfig { timer2_receives: Some(bit), ..Default::default() })));
            assert!(refuses(|| Uart::new(UartConfig { timer2_sends: Some(bit), ..Default::default() })));
            assert!(refuses(|| Uart::new(UartConfig { rxd: bit, ..Default::default() })));
            assert!(refuses(|| Uart::new(UartConfig { txd: bit, ..Default::default() })));
        }
        assert!(refuses(|| Timers::new(TimersConfig { control: 0, ..Default::default() })));
        assert!(refuses(|| Timers::new(TimersConfig { mode: 0, ..Default::default() })));
        assert!(refuses(|| Timers::new(TimersConfig { low: [0, 0x80], ..Default::default() })));
        assert!(refuses(|| Timers::new(TimersConfig { high: [0x80, 0], ..Default::default() })));
        assert!(refuses(|| Timers::new(TimersConfig { numbers: [0, 8], ..Default::default() })));
        assert!(refuses(|| Timer2::new(Timer2Config { control: 0, ..Default::default() })));
        assert!(refuses(|| Timer2::new(Timer2Config { capture_low: 0, ..Default::default() })));
        assert!(refuses(|| Timer2::new(Timer2Config { number: 8, ..Default::default() })));
        assert!(refuses(|| Uart::new(UartConfig { control: 0, ..Default::default() })));
        assert!(refuses(|| Uart::new(UartConfig { data: 0, ..Default::default() })));
        assert!(refuses(|| Uart::new(UartConfig { timer: 8, ..Default::default() })));
        assert!(refuses(|| Uart::new(UartConfig { timer2: 8, ..Default::default() })));
        assert!(refuses(|| ExternalInterrupt::new(ExternalInterruptConfig { interrupt: 32, ..int0 })));
        assert!(refuses(|| Timers::new(TimersConfig { interrupts: [1, 32], ..Default::default() })));
        assert!(refuses(|| Timer2::new(Timer2Config { interrupt: 32, ..Default::default() })));
        assert!(refuses(|| Uart::new(UartConfig { interrupt: 32, ..Default::default() })));
        assert!(!refuses(|| Uart::new(UartConfig { interrupt: 31, ..Default::default() })));
        assert!(refuses(|| Timers::new(TimersConfig { clocks_per_count: [12, 0], ..Default::default() })));
        assert!(refuses(|| Timer2::new(Timer2Config { clocks_per_count: 0, ..Default::default() })));
        assert!(refuses(|| Timer2::new(Timer2Config { clocks_per_baud_count: 0, ..Default::default() })));
        assert!(refuses(|| Uart::new(UartConfig { clocks_per_mode_0_bit: 0, ..Default::default() })));
        assert!(refuses(|| Uart::new(UartConfig { clocks_per_mode_2_pulse: 0, ..Default::default() })));
    }

    /// The way that the documentation of the module gives.
    #[test]
    fn a_register_can_choose_the_clocks_of_a_timer() {
        /// Each bit makes one of the timers count every clock.
        const FAST: u8 = 0xf8;

        #[derive(Default)]
        struct Chip {
            timers: Timers,
        }

        impl Device for Chip {
            fn write_sfr(&mut self, address: u8, value: u8, bus: &mut Bus) -> bool {
                if address != FAST {
                    return self.timers.write_sfr(address, value, bus);
                }
                bus.sfr[FAST] = value;
                let clocks_per_count = [0, 1].map(|timer| if value >> timer & 1 != 0 { 1 } else { 12 });
                self.timers = Timers::new(TimersConfig { clocks_per_count, ..Default::default() });
                true
            }

            fn advance(&mut self, clocks: u32, bus: &mut Bus) {
                self.timers.advance(clocks, bus);
            }
        }

        let mut machine = Machine::new(Config::default(), Chip::default());
        for (address, value) in [(sfr::TMOD, 0x11), (sfr::TCON, 0x50)] {
            machine.program_writes(address, value);
        }
        for (fast, counts) in [(0b00, [2, 2]), (0b10, [4, 26]), (0b01, [28, 28]), (0b00, [30, 30])] {
            machine.program_writes(FAST, fast);
            machine.pass_cycles(2);
            assert_eq!([machine.bus.sfr[sfr::TL0], machine.bus.sfr[sfr::TL1]], counts);
        }
    }
}
