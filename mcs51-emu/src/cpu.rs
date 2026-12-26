//! The processor: instructions, flags, interrupts and the sleeping states.

use crate::sfr::{self, ACC, B, DPH, DPL, IE, P2, PCON, PSW, SP};
use crate::{Bit, Device, Fault, Interrupt, Machine};

/// The length of each instruction of the original 8051 in machine cycles, by its first byte.
#[rustfmt::skip]
pub const CYCLES: [u8; 256] = [
//  0  1  2  3  4  5  6  7  8  9  a  b  c  d  e  f
    1, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // 0
    2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // 1
    2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // 2
    2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // 3
    2, 2, 1, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // 4
    2, 2, 1, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // 5
    2, 2, 1, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // 6
    2, 2, 2, 2, 1, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // 7
    2, 2, 2, 2, 4, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, // 8
    2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // 9
    2, 2, 1, 2, 4, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, // a
    2, 2, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, // b
    2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // c
    2, 2, 1, 1, 1, 2, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, // d
    2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // e
    2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // f
];

/// Bits of PSW.
const CY: u8 = 0x80;
const AC: u8 = 0x40;
const REGISTER_BANK: u8 = 0x18;
const OV: u8 = 0x04;
const P: u8 = 0x01;

/// Bits of PCON.
const IDLE: u8 = 0x01;
const POWER_DOWN: u8 = 0x02;

const ENABLE_ALL: Bit = Bit { address: IE, bit: 7 };

/// What the processor knows besides its registers.
#[derive(Clone, Debug, Default)]
pub struct State {
    /// The priorities at which a handler runs: bit 0 for low, bit 1 for high.
    active: u8,
    /// Another instruction runs before any interrupt.
    hold: bool,
}

/// Sets the registers to their values after a reset.
pub fn reset<D: Device>(machine: &mut Machine<D>) {
    machine.bus.sfr = sfr::Registers::default();
    machine.bus.sfr[SP] = 7;
    machine.pc = 0;
    machine.bus.pc = 0;
    machine.bus.clock = 0;
    machine.stack_peak = 0;
    machine.cpu = State::default();
}

pub fn step<D: Device>(machine: &mut Machine<D>) -> Result<(), Fault> {
    let result = machine.turn();
    match machine.bus.failure.take() {
        // A device that gives a reason knows more than the fault that its answer leads to.
        Some(message) => Err(Fault::Device { pc: machine.bus.pc, message }),
        None => result,
    }
}

pub fn is_halted<D: Device>(machine: &Machine<D>) -> bool {
    (machine.sleep() != 0 || machine.jumps_to_itself())
        && machine.config.interrupts.iter().all(|interrupt| machine.entry_priority(interrupt).is_none())
}

/// Time and interrupts.
impl<D: Device> Machine<D> {
    /// One step without a look at [`Bus::fail`](crate::Bus::fail).
    fn turn(&mut self) -> Result<(), Fault> {
        if let Some((interrupt, priority)) = self.next_interrupt() {
            self.bus.pc = self.pc;
            self.pass(self.config.interrupt_cycles);
            return self.enter(interrupt, priority);
        }
        match self.sleep() {
            0 => self.instruction(),
            sleep => {
                self.cpu.hold = false;
                let clocks = self.config.clocks_per_cycle;
                self.bus.clock += u64::from(clocks);
                if sleep & POWER_DOWN == 0 {
                    self.device.advance(clocks, &mut self.bus);
                }
                Ok(())
            }
        }
    }

    /// Lets machine cycles pass while the processor works.
    fn pass(&mut self, cycles: u8) {
        let clocks = u32::from(cycles) * self.config.clocks_per_cycle;
        self.bus.clock += u64::from(clocks);
        self.device.advance(clocks, &mut self.bus);
    }

    /// The bits of PCON that make the processor sleep.
    fn sleep(&self) -> u8 {
        self.bus.sfr[PCON] & (IDLE | POWER_DOWN)
    }

    /// The interrupt to enter now and its priority.
    fn next_interrupt(&self) -> Option<(Interrupt, u8)> {
        if self.cpu.hold || !self.is_set(ENABLE_ALL) {
            return None;
        }
        let requests = self.device.interrupts(&self.bus);
        [1, 0].into_iter().find_map(|priority| {
            let mut interrupts = self.config.interrupts.iter();
            let next = interrupts.find(|interrupt| {
                requests >> interrupt.number & 1 != 0 && self.entry_priority(interrupt) == Some(priority)
            })?;
            Some((*next, priority))
        })
    }

    /// The priority of `interrupt`, 1 for high, if the processor would enter its handler on a request.
    fn entry_priority(&self, interrupt: &Interrupt) -> Option<u8> {
        let priority = u8::from(interrupt.priority.is_some_and(|bit| self.is_set(bit)));
        let enabled = self.is_set(ENABLE_ALL) && self.is_set(interrupt.enable);
        (enabled && self.cpu.active >> priority == 0).then_some(priority)
    }

    fn enter(&mut self, interrupt: Interrupt, priority: u8) -> Result<(), Fault> {
        self.call(8 * u16::from(interrupt.number) + 3)?;
        self.cpu.active |= 1 << priority;
        self.bus.sfr[PCON] &= !(IDLE | POWER_DOWN);
        self.device.enter_interrupt(interrupt.number, &mut self.bus);
        Ok(())
    }

    /// Whether `address` holds bits that enable interrupts or set their priority.
    fn controls_interrupts(&self, address: u8) -> bool {
        address == ENABLE_ALL.address
            || self.config.interrupts.iter().any(|interrupt| {
                interrupt.enable.address == address || interrupt.priority.is_some_and(|bit| bit.address == address)
            })
    }

    fn is_set(&self, bit: Bit) -> bool {
        self.bus.sfr[bit.address] >> bit.bit & 1 != 0
    }

    fn jumps_to_itself(&self) -> bool {
        let code = |offset| self.code(self.pc.wrapping_add(offset));
        let target = || match code(0)? {
            0x80 => Some(self.pc.wrapping_add(2).wrapping_add_signed((code(1)? as i8).into())),
            0x02 => Some(u16::from_be_bytes([code(1)?, code(2)?])),
            opcode if opcode & 0x1f == 0x01 => Some(page_target(self.pc.wrapping_add(2), opcode, code(1)?)),
            _ => None,
        };
        target() == Some(self.pc)
    }
}

/// Instructions.
impl<D: Device> Machine<D> {
    /// Does the instruction at `pc`. A fault leaves the registers and memories as they were before the instruction, but
    /// its time has passed.
    fn instruction(&mut self) -> Result<(), Fault> {
        self.bus.pc = self.pc;
        let opcode = self.fetch()?;
        self.pass(self.config.cycles[usize::from(opcode)]);
        let result = self.execute(opcode);
        match result {
            Ok(()) => {
                let parity = self.bus.sfr[ACC].count_ones() as u8 & P;
                self.bus.sfr[PSW] = self.bus.sfr[PSW] & !P | parity;
            }
            Err(_) => self.pc = self.bus.pc,
        }
        result
    }

    /// Everything that can fault comes first in each instruction: the bytes of the instruction, then RAM, then devices
    /// and registers.
    fn execute(&mut self, opcode: u8) -> Result<(), Fault> {
        self.cpu.hold = false;
        match opcode {
            0x00 => {}
            // inc, dec
            0x04 => self.bus.sfr[ACC] = self.bus.sfr[ACC].wrapping_add(1),
            0x05..=0x0f => drop(self.modify(opcode, |value| value.wrapping_add(1))?),
            0x14 => self.bus.sfr[ACC] = self.bus.sfr[ACC].wrapping_sub(1),
            0x15..=0x1f => drop(self.modify(opcode, |value| value.wrapping_sub(1))?),
            0xa3 => self.set_dptr(self.dptr().wrapping_add(1)),

            // add, addc, subb, mul, div, da
            0x24..=0x2f => self.add(opcode, false)?,
            0x34..=0x3f => self.add(opcode, self.carry())?,
            0x94..=0x9f => {
                let (a, operand) = (self.bus.sfr[ACC], self.operand(opcode)?);
                let difference = u16::from(a).wrapping_sub(operand.into()).wrapping_sub(self.carry().into());
                self.set_sum(a, operand, difference);
            }
            0xa4 => {
                let [high, low] = (u16::from(self.bus.sfr[ACC]) * u16::from(self.bus.sfr[B])).to_be_bytes();
                self.bus.sfr[ACC] = low;
                self.bus.sfr[B] = high;
                self.set_flags(CY | OV, if high != 0 { OV } else { 0 });
            }
            0x84 => {
                let (a, b) = (self.bus.sfr[ACC], self.bus.sfr[B]);
                // The manual leaves the results of a division by zero undefined. Here the registers keep their values.
                if let (Some(quotient), Some(remainder)) = (a.checked_div(b), a.checked_rem(b)) {
                    self.bus.sfr[ACC] = quotient;
                    self.bus.sfr[B] = remainder;
                }
                self.set_flags(CY | OV, if b == 0 { OV } else { 0 });
            }
            0xd4 => {
                let mut value = u16::from(self.bus.sfr[ACC]);
                let mut carry = self.carry();
                if value & 0x0f > 9 || self.bus.sfr[PSW] & AC != 0 {
                    value += 0x06;
                    carry |= value > 0xff;
                    value &= 0xff;
                }
                if carry || value > 0x9f {
                    value += 0x60;
                    carry |= value > 0xff;
                }
                self.bus.sfr[ACC] = value as u8;
                self.set_carry(carry);
            }

            // orl, anl, xrl
            0x42 | 0x43 => self.modify_direct(opcode, |value, operand| value | operand)?,
            0x44..=0x4f => {
                let operand = self.operand(opcode)?;
                self.bus.sfr[ACC] |= operand;
            }
            0x52 | 0x53 => self.modify_direct(opcode, |value, operand| value & operand)?,
            0x54..=0x5f => {
                let operand = self.operand(opcode)?;
                self.bus.sfr[ACC] &= operand;
            }
            0x62 | 0x63 => self.modify_direct(opcode, |value, operand| value ^ operand)?,
            0x64..=0x6f => {
                let operand = self.operand(opcode)?;
                self.bus.sfr[ACC] ^= operand;
            }

            // clr, cpl, swap and the rotations of A
            0xe4 => self.bus.sfr[ACC] = 0,
            0xf4 => self.bus.sfr[ACC] = !self.bus.sfr[ACC],
            0xc4 => self.bus.sfr[ACC] = self.bus.sfr[ACC].rotate_left(4),
            0x03 => self.bus.sfr[ACC] = self.bus.sfr[ACC].rotate_right(1),
            0x23 => self.bus.sfr[ACC] = self.bus.sfr[ACC].rotate_left(1),
            0x13 => {
                let a = self.bus.sfr[ACC];
                self.bus.sfr[ACC] = a >> 1 | u8::from(self.carry()) << 7;
                self.set_carry(a & 0x01 != 0);
            }
            0x33 => {
                let a = self.bus.sfr[ACC];
                self.bus.sfr[ACC] = a << 1 | u8::from(self.carry());
                self.set_carry(a & 0x80 != 0);
            }

            // Bits
            0xc3 => self.set_carry(false),
            0xd3 => self.set_carry(true),
            0xb3 => self.set_carry(!self.carry()),
            0xc2 => {
                let bit = self.fetch()?;
                self.write_bit(bit, false);
            }
            0xd2 => {
                let bit = self.fetch()?;
                self.write_bit(bit, true);
            }
            0xb2 => {
                let bit = self.fetch()?;
                let value = self.read_bit(bit, true);
                self.write_bit(bit, !value);
            }
            0x92 => {
                let bit = self.fetch()?;
                self.write_bit(bit, self.carry());
            }
            0xa2 => {
                let bit = self.fetch()?;
                let value = self.read_bit(bit, false);
                self.set_carry(value);
            }
            0x72 | 0xa0 => {
                let bit = self.fetch()?;
                let value = self.read_bit(bit, false) != (opcode == 0xa0);
                self.set_carry(self.carry() | value);
            }
            0x82 | 0xb0 => {
                let bit = self.fetch()?;
                let value = self.read_bit(bit, false) != (opcode == 0xb0);
                self.set_carry(self.carry() & value);
            }

            // mov
            0x74 => {
                let value = self.fetch()?;
                self.bus.sfr[ACC] = value;
            }
            0x75 => {
                let (address, value) = (self.fetch()?, self.fetch()?);
                self.write_direct(address, value);
            }
            0x76..=0x7f => {
                let value = self.fetch()?;
                let address = self.ram_operand(opcode)?;
                self.bus.iram[address] = value;
            }
            0x85 => {
                let (from, to) = (self.fetch()?, self.fetch()?);
                let value = self.read_direct(from, false);
                self.write_direct(to, value);
            }
            0x86..=0x8f => {
                let to = self.fetch()?;
                let from = self.ram_operand(opcode)?;
                self.write_direct(to, self.bus.iram[from]);
            }
            0xa6..=0xaf => {
                let from = self.fetch()?;
                let to = self.ram_operand(opcode)?;
                self.bus.iram[to] = self.read_direct(from, false);
            }
            0xe5..=0xef => {
                let value = self.operand(opcode)?;
                self.bus.sfr[ACC] = value;
            }
            0xf5 => {
                let to = self.fetch()?;
                self.write_direct(to, self.bus.sfr[ACC]);
            }
            0xf6..=0xff => {
                let to = self.ram_operand(opcode)?;
                self.bus.iram[to] = self.bus.sfr[ACC];
            }
            0x90 => {
                let value = self.fetch_word()?;
                self.set_dptr(value);
            }

            // movc, movx
            0x83 => self.load_code(self.pc)?,
            0x93 => self.load_code(self.dptr())?,
            0xe0 => self.load_xdata(self.dptr())?,
            0xe2 | 0xe3 => {
                let address = self.paged_address(opcode);
                self.load_xdata(address)?;
            }
            0xf0 => self.store_xdata(self.dptr())?,
            0xf2 | 0xf3 => {
                let address = self.paged_address(opcode);
                self.store_xdata(address)?;
            }

            // push, pop, xch, xchd
            0xc0 => {
                let from = self.fetch()?;
                let top = self.grow_stack(1)?;
                self.bus.iram[top] = self.read_direct(from, false);
            }
            0xd0 => {
                let to = self.fetch()?;
                let value = self.pop()?;
                self.write_direct(to, value);
            }
            0xc5 => {
                let address = self.fetch()?;
                let value = self.read_direct(address, false);
                self.write_direct(address, self.bus.sfr[ACC]);
                self.bus.sfr[ACC] = value;
            }
            0xc6..=0xcf => {
                let address = self.ram_operand(opcode)?;
                std::mem::swap(&mut self.bus.iram[address], &mut self.bus.sfr[ACC]);
            }
            0xd6 | 0xd7 => {
                let address = self.ram_operand(opcode)?;
                let (a, value) = (self.bus.sfr[ACC], self.bus.iram[address]);
                self.bus.sfr[ACC] = a & 0xf0 | value & 0x0f;
                self.bus.iram[address] = value & 0xf0 | a & 0x0f;
            }

            // Jumps
            0x80 => self.branch(true)?,
            0x40 => self.branch(self.carry())?,
            0x50 => self.branch(!self.carry())?,
            0x60 => self.branch(self.bus.sfr[ACC] == 0)?,
            0x70 => self.branch(self.bus.sfr[ACC] != 0)?,
            0x10 => {
                let (bit, offset) = (self.fetch()?, self.fetch()?);
                if self.read_bit(bit, true) {
                    self.write_bit(bit, false);
                    self.jump_by(offset);
                }
            }
            0x20 | 0x30 => {
                let (bit, offset) = (self.fetch()?, self.fetch()?);
                if self.read_bit(bit, false) == (opcode == 0x20) {
                    self.jump_by(offset);
                }
            }
            0xb4..=0xbf => {
                let (operand, offset) = (self.fetch()?, self.fetch()?);
                let (left, right) = match opcode {
                    0xb4 => (self.bus.sfr[ACC], operand),
                    0xb5 => (self.bus.sfr[ACC], self.read_direct(operand, false)),
                    _ => (self.bus.iram[self.ram_operand(opcode)?], operand),
                };
                self.set_carry(left < right);
                if left != right {
                    self.jump_by(offset);
                }
            }
            0xd5 => {
                let (address, offset) = (self.fetch()?, self.fetch()?);
                let value = self.read_direct(address, true).wrapping_sub(1);
                self.write_direct(address, value);
                if value != 0 {
                    self.jump_by(offset);
                }
            }
            0xd8..=0xdf => {
                let offset = self.fetch()?;
                if self.modify(opcode, |value| value.wrapping_sub(1))? != 0 {
                    self.jump_by(offset);
                }
            }
            0x73 => self.pc = self.dptr().wrapping_add(self.bus.sfr[ACC].into()),
            0x02 => self.pc = self.fetch_word()?,
            0x12 => {
                let target = self.fetch_word()?;
                self.call(target)?;
            }
            0x01 | 0x21 | 0x41 | 0x61 | 0x81 | 0xa1 | 0xc1 | 0xe1 => {
                let low = self.fetch()?;
                self.pc = page_target(self.pc, opcode, low);
            }
            0x11 | 0x31 | 0x51 | 0x71 | 0x91 | 0xb1 | 0xd1 | 0xf1 => {
                let low = self.fetch()?;
                self.call(page_target(self.pc, opcode, low))?;
            }
            0x22 => self.ret()?,
            0x32 => {
                self.ret()?;
                // The handler that ends is the one of high priority if both run.
                self.cpu.active &= if self.cpu.active & 2 != 0 { 1 } else { 0 };
                self.cpu.hold = true;
            }
            0xa5 => return Err(Fault::UndefinedInstruction { pc: self.bus.pc }),
        }
        Ok(())
    }

    fn code(&self, address: u16) -> Option<u8> {
        let place = self.device.code_address(address, &self.bus).unwrap_or(address.into());
        self.bus.code.read(place)
    }

    fn read_code(&self, address: u16) -> Result<u8, Fault> {
        self.code(address).ok_or(Fault::NoCode { pc: self.bus.pc, address })
    }

    fn fetch(&mut self) -> Result<u8, Fault> {
        let byte = self.read_code(self.pc)?;
        self.pc = self.pc.wrapping_add(1);
        Ok(byte)
    }

    fn fetch_word(&mut self) -> Result<u16, Fault> {
        Ok(u16::from_be_bytes([self.fetch()?, self.fetch()?]))
    }

    fn dptr(&self) -> u16 {
        u16::from_be_bytes([self.bus.sfr[DPH], self.bus.sfr[DPL]])
    }

    fn set_dptr(&mut self, value: u16) {
        let [high, low] = value.to_be_bytes();
        self.bus.sfr[DPH] = high;
        self.bus.sfr[DPL] = low;
    }

    fn carry(&self) -> bool {
        self.bus.sfr[PSW] & CY != 0
    }

    fn set_carry(&mut self, carry: bool) {
        self.set_flags(CY, if carry { CY } else { 0 });
    }

    /// Sets the bits `mask` of PSW to those of `flags`.
    fn set_flags(&mut self, mask: u8, flags: u8) {
        self.bus.sfr[PSW] = self.bus.sfr[PSW] & !mask | flags;
    }

    fn read_direct(&mut self, address: u8, latch: bool) -> u8 {
        match address {
            0..=0x7f => self.bus.iram[usize::from(address)],
            SP | DPL | DPH | PSW | ACC | B => self.bus.sfr[address],
            _ => {
                self.cpu.hold |= self.controls_interrupts(address);
                self.device.read_sfr(address, latch, &mut self.bus).unwrap_or_else(|| self.bus.sfr[address])
            }
        }
    }

    fn write_direct(&mut self, address: u8, value: u8) {
        match address {
            0..=0x7f => self.bus.iram[usize::from(address)] = value,
            SP | DPL | DPH | PSW | ACC | B => self.bus.sfr[address] = value,
            _ => {
                self.cpu.hold |= self.controls_interrupts(address);
                if !self.device.write_sfr(address, value, &mut self.bus) {
                    self.bus.sfr[address] = value;
                }
            }
        }
    }

    fn read_bit(&mut self, bit: u8, latch: bool) -> bool {
        self.read_direct(byte_of_bit(bit), latch) >> (bit & 7) & 1 != 0
    }

    fn write_bit(&mut self, bit: u8, value: bool) {
        let address = byte_of_bit(bit);
        let rest = self.read_direct(address, true) & !(1 << (bit & 7));
        self.write_direct(address, rest | u8::from(value) << (bit & 7));
    }

    /// Where the register R0 to R7 that the low bits of `opcode` name is in RAM.
    fn register(&self, opcode: u8) -> usize {
        usize::from(self.bus.sfr[PSW] & REGISTER_BANK | opcode & 7)
    }

    /// The address in RAM that the low four bits of an opcode name: 6 and 7 what R0 or R1 points to, 8 to 15 a register.
    fn ram_operand(&self, opcode: u8) -> Result<usize, Fault> {
        if opcode & 8 != 0 {
            return Ok(self.register(opcode));
        }
        self.ram(self.bus.iram[self.register(opcode & 1)].into())
    }

    /// `address` as an index into RAM, if the chip has that much.
    fn ram(&self, address: u16) -> Result<usize, Fault> {
        let index = usize::from(address);
        if index < self.config.iram_size { Ok(index) } else { Err(Fault::NoIram { pc: self.bus.pc, address }) }
    }

    /// The value that the low four bits of an opcode name: 4 the next byte of the instruction, 5 a direct address, the
    /// others as in [`Self::ram_operand`].
    fn operand(&mut self, opcode: u8) -> Result<u8, Fault> {
        match opcode & 0x0f {
            4 => self.fetch(),
            5 => {
                let address = self.fetch()?;
                Ok(self.read_direct(address, false))
            }
            _ => Ok(self.bus.iram[self.ram_operand(opcode)?]),
        }
    }

    /// Changes the operand of an opcode as in [`Self::operand`], but not a constant, and returns the new value.
    fn modify(&mut self, opcode: u8, change: impl Fn(u8) -> u8) -> Result<u8, Fault> {
        if opcode & 0x0f == 5 {
            let address = self.fetch()?;
            let value = change(self.read_direct(address, true));
            self.write_direct(address, value);
            return Ok(value);
        }
        let address = self.ram_operand(opcode)?;
        self.bus.iram[address] = change(self.bus.iram[address]);
        Ok(self.bus.iram[address])
    }

    /// `anl`, `orl` and `xrl` on a direct address, with A if the opcode ends in 2 and with a constant if it ends in 3.
    fn modify_direct(&mut self, opcode: u8, change: impl Fn(u8, u8) -> u8) -> Result<(), Fault> {
        let address = self.fetch()?;
        let operand = if opcode & 1 == 0 { self.bus.sfr[ACC] } else { self.fetch()? };
        let value = change(self.read_direct(address, true), operand);
        self.write_direct(address, value);
        Ok(())
    }

    fn add(&mut self, opcode: u8, carry: bool) -> Result<(), Fault> {
        let (a, operand) = (self.bus.sfr[ACC], self.operand(opcode)?);
        self.set_sum(a, operand, u16::from(a) + u16::from(operand) + u16::from(carry));
        Ok(())
    }

    /// Puts the sum or difference of `a` and `b` into A and sets CY, AC and OV.
    fn set_sum(&mut self, a: u8, b: u8, result: u16) {
        self.bus.sfr[ACC] = result as u8;
        // Bit n is the carry or borrow into bit n.
        let carries = u16::from(a ^ b) ^ result;
        let carry = |bit: u32| carries >> bit & 1 != 0;
        let mut flags = 0;
        for (set, flag) in [(carry(8), CY), (carry(4), AC), (carry(8) != carry(7), OV)] {
            if set {
                flags |= flag;
            }
        }
        self.set_flags(CY | AC | OV, flags);
    }

    fn load_code(&mut self, base: u16) -> Result<(), Fault> {
        let value = self.read_code(base.wrapping_add(self.bus.sfr[ACC].into()))?;
        self.bus.sfr[ACC] = value;
        Ok(())
    }

    /// The address of `movx` by R0 or R1. The high byte is what the program wrote to P2.
    fn paged_address(&mut self, opcode: u8) -> u16 {
        let low = self.bus.iram[self.register(opcode & 1)];
        let high = self.device.read_sfr(P2, true, &mut self.bus).unwrap_or_else(|| self.bus.sfr[P2]);
        u16::from_be_bytes([high, low])
    }

    fn load_xdata(&mut self, address: u16) -> Result<(), Fault> {
        let value = match self.device.read_xdata(address, &mut self.bus) {
            Some(value) => value,
            None => self.bus.xdata[self.xdata(address)?],
        };
        self.bus.sfr[ACC] = value;
        Ok(())
    }

    fn store_xdata(&mut self, address: u16) -> Result<(), Fault> {
        let value = self.bus.sfr[ACC];
        if !self.device.write_xdata(address, value, &mut self.bus) {
            let index = self.xdata(address)?;
            self.bus.xdata[index] = value;
        }
        Ok(())
    }

    /// `address` as an index into XDATA, if the chip has plain memory there.
    fn xdata(&self, address: u16) -> Result<usize, Fault> {
        if self.config.xdata.iter().any(|range| range.contains(&address)) {
            Ok(address.into())
        } else {
            Err(Fault::NoXdata { pc: self.bus.pc, address })
        }
    }

    /// Makes room for `bytes` bytes on the stack and returns the address of the first.
    fn grow_stack(&mut self, bytes: u8) -> Result<usize, Fault> {
        let old = self.bus.sfr[SP];
        let first = self.ram(u16::from(old) + 1)?;
        self.ram(u16::from(old) + u16::from(bytes))?;
        let new = old + bytes;
        self.bus.sfr[SP] = new;
        self.stack_peak = self.stack_peak.max(new);
        Ok(first)
    }

    fn pop(&mut self) -> Result<u8, Fault> {
        let top = self.bus.sfr[SP];
        let value = self.bus.iram[self.ram(top.into())?];
        self.bus.sfr[SP] = top.wrapping_sub(1);
        Ok(value)
    }

    fn call(&mut self, target: u16) -> Result<(), Fault> {
        let first = self.grow_stack(2)?;
        self.bus.iram[first..first + 2].copy_from_slice(&self.pc.to_le_bytes());
        self.pc = target;
        Ok(())
    }

    fn ret(&mut self) -> Result<(), Fault> {
        let top = self.bus.sfr[SP];
        let high = self.bus.iram[self.ram(top.into())?];
        let low = self.bus.iram[self.ram(top.wrapping_sub(1).into())?];
        self.bus.sfr[SP] = top.wrapping_sub(2);
        self.pc = u16::from_be_bytes([high, low]);
        Ok(())
    }

    fn branch(&mut self, condition: bool) -> Result<(), Fault> {
        let offset = self.fetch()?;
        if condition {
            self.jump_by(offset);
        }
        Ok(())
    }

    fn jump_by(&mut self, offset: u8) {
        self.pc = self.pc.wrapping_add_signed((offset as i8).into());
    }
}

/// The target of `ajmp` and `acall`: in the 2 KiB of the next instruction, at `next`.
fn page_target(next: u16, opcode: u8, low: u8) -> u16 {
    next & 0xf800 | u16::from(opcode >> 5) << 8 | u16::from(low)
}

/// The direct address of the byte that holds the bit address `bit`.
fn byte_of_bit(bit: u8) -> u8 {
    if bit < 0x80 { 0x20 + bit / 8 } else { bit & 0xf8 }
}

#[cfg(test)]
mod tests;
