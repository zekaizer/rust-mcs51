//! A model of a peripheral, and tests of a program that drives it. Copy it to start with the model of your chip.
//!
//! The peripheral is invented. It adds up to eight bytes: the program puts them into a FIFO and sets a start bit, the
//! unit is busy for a while, then it asks for an interrupt and has the sum ready.
//!
//! ```text
//! cargo run --example checksum
//! cargo test --example checksum
//! ```

use std::time::Duration;

use mcs51_emu::peripherals::Standard8052;
use mcs51_emu::{Bit, Bus, Config, Device, Fault, Image, Interrupt, Machine, sfr};

/// Bit 0 starts the unit, bit 1 lets its interrupt out.
const CONTROL: u16 = 0x8000;
/// Bit 0: busy. Bit 1: done; a write with this bit set clears it.
const STATUS: u16 = 0x8001;
const FIFO: u16 = 0x8002;
const SUM: u16 = 0x8003;

const INTERRUPT: Interrupt = Interrupt { number: 6, enable: Bit { address: sfr::IE, bit: 6 }, priority: None };
const FIFO_SIZE: usize = 8;
const CLOCKS_PER_BYTE: u64 = 64;

#[derive(Debug, Default)]
struct Checksum {
    fifo: Vec<u8>,
    /// While the unit is busy, the time at which it is done.
    done_at: Option<u64>,
    done: bool,
    interrupt_on: bool,
    sum: u8,
}

impl Device for Checksum {
    fn reset(&mut self, _: &mut Bus) {
        *self = Checksum::default();
    }

    fn read_xdata(&mut self, address: u16, _: &mut Bus) -> Option<u8> {
        match address {
            CONTROL => Some(u8::from(self.interrupt_on) << 1),
            STATUS => Some(u8::from(self.done_at.is_some()) | u8::from(self.done) << 1),
            SUM => Some(self.sum),
            _ => None,
        }
    }

    fn write_xdata(&mut self, address: u16, value: u8, bus: &mut Bus) -> bool {
        match address {
            CONTROL => {
                self.interrupt_on = value & 2 != 0;
                if value & 1 != 0 {
                    self.done_at = Some(bus.clock + self.fifo.len() as u64 * CLOCKS_PER_BYTE);
                }
            }
            STATUS => self.done &= value & 2 == 0,
            FIFO if self.done_at.is_some() => bus.fail("the program writes the FIFO while the unit is busy"),
            FIFO if self.fifo.len() == FIFO_SIZE => bus.fail("the program writes the FIFO while it is full"),
            FIFO => self.fifo.push(value),
            _ => return false,
        }
        true
    }

    fn advance(&mut self, _: u32, bus: &mut Bus) {
        if self.done_at.is_some_and(|time| time <= bus.clock) {
            self.done_at = None;
            self.done = true;
            self.sum = self.fifo.drain(..).fold(0, u8::wrapping_add);
        }
    }

    fn interrupts(&self, _: &Bus) -> u32 {
        u32::from(self.done && self.interrupt_on) << INTERRUPT.number
    }
}

/// Adds 1, 2, 3 and 4 and sends the sum over the serial port. A real test reads its program from a file with
/// `Image::parse`.
const PROGRAM: [u8; 32] = [
    0x75, 0x98, 0x80, //       mov SCON, #0x80 ; mode 2
    0x75, 0xa8, 0xc0, //       mov IE, #0xc0
    0x90, 0x80, 0x02, //       mov dptr, #FIFO
    0xe4, //                   clr a
    0x04, //             next: inc a
    0xf0, //                   movx @dptr, a
    0xb4, 0x04, 0xfb, //       cjne a, #4, next
    0x90, 0x80, 0x00, //       mov dptr, #CONTROL
    0x74, 0x03, //             mov a, #3
    0xf0, //                   movx @dptr, a
    0x43, 0x87, 0x01, //       orl PCON, #1 ; sleep until the handler has run
    0x90, 0x80, 0x03, //       mov dptr, #SUM
    0xe0, //                   movx a, @dptr
    0xf5, 0x99, //             mov SBUF, a
    0x80, 0xfe, //             sjmp .
];

const HANDLER: [u8; 7] = [
    0x90, 0x80, 0x01, // mov dptr, #STATUS
    0x74, 0x02, //       mov a, #2
    0xf0, //             movx @dptr, a
    0x32, //             reti
];

/// The chip: an 8052 with memory on both sides of the registers of the unit, and one interrupt more.
fn chip<D: Device>(unit: D) -> Machine<(Standard8052, D)> {
    let mut config = Config { xdata: [0x0000..=0x7fff, 0x9000..=0xffff].into(), ..Config::default() };
    config.interrupts.push(INTERRUPT);
    let mut machine = Machine::new(config, (Standard8052::default(), unit));
    machine.load(&Image::from_binary(0, &PROGRAM));
    machine.load(&Image::from_binary(8 * usize::from(INTERRUPT.number) + 3, &HANDLER));
    machine
}

fn main() -> Result<(), Fault> {
    let mut machine = chip(Checksum::default());
    machine.run_for(Duration::from_millis(1))?;
    let (standard, unit) = &machine.device;
    println!("sent {:?}, the unit is {unit:?}", standard.uart.sent());
    Ok(())
}

#[cfg(test)]
mod tests {
    use mcs51_emu::Address::Xdata;
    use mcs51_emu::Effect::{Read, Write};
    use mcs51_emu::Recorder;

    use super::*;

    #[test]
    fn the_sum_arrives() {
        let mut machine = chip(Checksum::default());
        let limit = Duration::from_millis(1);
        assert!(machine.run_until(limit, |machine| !machine.device.0.uart.sent().is_empty()).unwrap());
        assert_eq!(machine.device.0.uart.sent(), [10]);
    }

    #[test]
    fn the_program_waits_for_the_unit_before_it_reads_the_sum() {
        let mut machine = chip(Recorder::new(Checksum::default()));
        machine.run_for(Duration::from_millis(1)).unwrap();
        let expected = [
            Write(Xdata(FIFO), 1),
            Write(Xdata(FIFO), 2),
            Write(Xdata(FIFO), 3),
            Write(Xdata(FIFO), 4),
            Write(Xdata(CONTROL), 3),
            Write(Xdata(STATUS), 2),
            Read(Xdata(SUM), 10),
        ];
        assert_eq!(machine.device.1.effects(), expected);
    }

    #[test]
    fn a_program_that_does_not_wait_is_found() {
        let mut machine = chip(Checksum::default());
        machine.load(&Image::from_binary(0x15, &[0x80, 0xef])); // sjmp 0x06, where it fills the FIFO, instead of sleeping
        let fault = machine.run_for(Duration::from_millis(1)).unwrap_err();
        assert_eq!(fault.to_string(), "0x000b: the program writes the FIFO while the unit is busy");
    }
}
