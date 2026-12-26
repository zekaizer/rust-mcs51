//! The processor: instructions, flags, interrupts and the sleeping states.

use crate::{Device, Fault, Machine};

/// The length of each instruction of the original 8051 in machine cycles, by its first byte.
pub const CYCLES: [u8; 256] = [1; 256];

/// Sets the registers to their values after a reset.
pub fn reset<D: Device>(machine: &mut Machine<D>) {
    machine.bus.sfr = Default::default();
    machine.pc = 0;
}

pub fn step<D: Device>(machine: &mut Machine<D>) -> Result<(), Fault> {
    Err(Fault::UndefinedInstruction { pc: machine.pc })
}

pub fn is_halted<D: Device>(_machine: &Machine<D>) -> bool {
    false
}
