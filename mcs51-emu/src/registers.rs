use std::fmt;

use crate::sfr::{ACC, B, DPH, DPL, PSW, SP};
use crate::{Bus, Machine};

/// The registers of the processor at one moment, to compare and to print.
///
/// ```
/// use mcs51_emu::{Config, Image, Machine};
///
/// let mut machine = Machine::new(Config::default(), ());
/// machine.load(&Image::from_binary(0, &[0x79, 0x2a, 0x74, 0x07])); // mov r1,#42; mov a,#7
/// machine.step()?;
/// machine.step()?;
///
/// let registers = machine.registers();
/// assert_eq!((registers.pc, registers.a, registers.r[1]), (4, 7, 42));
/// println!("{registers}");
/// # Ok::<(), mcs51_emu::Fault>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Registers {
    /// The address of the next instruction.
    pub pc: u16,
    /// The accumulator.
    pub a: u8,
    /// The register for `mul` and `div`.
    pub b: u8,
    /// The flags and the register bank.
    pub psw: u8,
    /// The stack pointer: the address of the last byte on the stack.
    pub sp: u8,
    /// The data pointer.
    pub dptr: u16,
    /// R0 to R7 of the bank in use.
    pub r: [u8; 8],
}

impl Registers {
    /// The register bank in use, 0 to 3. It begins at `8 * bank` in internal RAM.
    pub fn bank(&self) -> u8 {
        self.psw >> 3 & 3
    }
}

/// One line with every register, and the flags of PSW that are set by name.
impl fmt::Display for Registers {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let Registers { pc, a, b, psw, sp, dptr, r } = self;
        write!(f, "pc={pc:#06x} a={a:#04x} b={b:#04x} dptr={dptr:#06x} sp={sp:#04x} psw={psw:#04x} (")?;
        for (bit, name) in [(7, "cy "), (6, "ac "), (5, "f0 "), (2, "ov "), (0, "p ")] {
            if psw >> bit & 1 != 0 {
                f.write_str(name)?;
            }
        }
        write!(f, "bank {}) r0-r7=", self.bank())?;
        write_bytes(f, r)
    }
}

impl<D> Machine<D> {
    /// The registers as they are now. After a [`Fault`](crate::Fault), as they were before the instruction that did it.
    pub fn registers(&self) -> Registers {
        let Bus { sfr, iram, .. } = &self.bus;
        let bank = usize::from(sfr[PSW] & 0x18);
        Registers {
            pc: self.pc,
            a: sfr[ACC],
            b: sfr[B],
            psw: sfr[PSW],
            sp: sfr[SP],
            dptr: u16::from_be_bytes([sfr[DPH], sfr[DPL]]),
            r: std::array::from_fn(|number| iram[bank + number]),
        }
    }
}

/// What one wants to see when a test fails: the registers, and on a second line the end of the stack, where the
/// addresses are to which the calls return, low byte first. Goes well after a [`Fault`](crate::Fault):
///
/// ```should_panic
/// use mcs51_emu::{Config, Image, Machine};
///
/// let mut machine = Machine::new(Config::default(), ());
/// machine.load(&Image::from_binary(0, &[0x12, 0x01, 0x00])); // lcall 0x100, where nothing is
/// if let Err(fault) = machine.run_for(std::time::Duration::from_millis(1)) {
///     panic!("{fault}\n{machine}");
/// }
/// ```
impl<D> fmt::Display for Machine<D> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let registers = self.registers();
        let end = usize::from(registers.sp);
        let start = end.saturating_sub(15);
        write!(f, "{registers}\nstack {start:#04x}..={end:#04x}: ")?;
        write_bytes(f, &self.bus.iram[start..=end])
    }
}

fn write_bytes(f: &mut fmt::Formatter, bytes: &[u8]) -> fmt::Result {
    for (index, byte) in bytes.iter().enumerate() {
        write!(f, "{}{byte:02x}", if index == 0 { "" } else { " " })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Config;

    #[test]
    fn registers_come_from_the_bank_in_use() {
        let mut machine = Machine::new(Config::default(), ());
        machine.bus.iram[0x10..0x18].copy_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
        machine.pc = 0x1234;
        for (address, value) in [(ACC, 0xa1), (B, 0xb2), (PSW, 0xd1), (SP, 0x11), (DPH, 0x80), (DPL, 0x01)] {
            machine.bus.sfr[address] = value;
        }
        let registers = machine.registers();
        let expected =
            Registers { pc: 0x1234, a: 0xa1, b: 0xb2, psw: 0xd1, sp: 0x11, dptr: 0x8001, r: [1, 2, 3, 4, 5, 6, 7, 8] };
        assert_eq!(registers, expected);
        assert_eq!(registers.bank(), 2);
        assert_eq!(
            registers.to_string(),
            "pc=0x1234 a=0xa1 b=0xb2 dptr=0x8001 sp=0x11 psw=0xd1 (cy ac p bank 2) r0-r7=01 02 03 04 05 06 07 08"
        );
    }

    #[test]
    fn a_machine_prints_the_end_of_its_stack() {
        let mut machine = Machine::new(Config::default(), ());
        let stack = |machine: &Machine<()>| machine.to_string().lines().nth(1).unwrap().to_owned();
        machine.bus.iram[..3].copy_from_slice(&[1, 2, 3]);
        machine.bus.sfr[SP] = 2;
        assert_eq!(stack(&machine), "stack 0x00..=0x02: 01 02 03");
        machine.bus.iram[0xf0..].fill(0x5a);
        machine.bus.sfr[SP] = 0xff;
        assert_eq!(stack(&machine), format!("stack 0xf0..=0xff:{}", " 5a".repeat(16)));
    }
}
