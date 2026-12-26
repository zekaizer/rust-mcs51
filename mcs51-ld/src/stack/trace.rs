//! What a walk went through: which instructions and calls each run of a function has, and which variables of C they use.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::machine::{Machine, State, length};
use super::search::Call;
use crate::sdcc::{Layout, Memory, Place};

/// The first frame is the one that the walk began with.
#[derive(Default)]
pub struct Trace {
    pub frames: Vec<Frame>,
    /// By the calls that the walk has followed itself.
    by_calls: HashMap<Vec<Call>, usize>,
}

/// A run of a function, together with what it jumps to.
pub struct Frame {
    pub function: u16,
    pub steps: BTreeMap<u16, Step>,
    /// The calls, by their instruction.
    pub calls: BTreeSet<(u16, Callee)>,
}

/// An instruction.
#[derive(Default)]
pub struct Step {
    /// What can run after it in the same function.
    pub next: BTreeSet<u16>,
    pub uses: BTreeSet<(Place, Access)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Callee {
    /// The first frame of another walk, the one that began at this address.
    Function(u16),
    /// A frame of the same walk.
    Frame(usize),
}

/// What an instruction does with a variable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Access {
    Read,
    Write,
    /// Reads it, then writes it.
    Change,
    /// Puts its address somewhere else than into the operand of the next instruction. Nobody follows what becomes of it.
    Address,
}

impl Trace {
    /// The frame of the code that these `calls` lead to. Without any it is that of the function at `entry`.
    pub fn frame(&mut self, entry: u16, calls: &[Call]) -> usize {
        // An `lcall` over a jump only puts an address on the stack. What follows is a part of the same function.
        let calls = calls.iter().filter(|call| !call.is_address).cloned().collect::<Vec<_>>();
        *self.by_calls.entry(calls).or_insert_with_key(|calls| {
            let function = calls.last().map_or(entry, |call| call.function);
            self.frames.push(Frame { function, steps: BTreeMap::new(), calls: BTreeSet::new() });
            self.frames.len() - 1
        })
    }
}

impl Frame {
    pub fn visit(&mut self, state: &State, machine: &Machine, layout: &Layout) {
        let step = self.steps.entry(state.pc).or_default();
        if layout.code(state.pc).is_some() {
            step.uses.extend(uses(state, machine, layout));
        }
    }

    pub fn follow(&mut self, at: u16, next: u16) {
        self.steps.entry(at).or_default().next.insert(next);
    }
}

/// What the operand behind the opcode has to do with a direct address.
fn direct(opcode: u8) -> Option<Access> {
    match opcode {
        0x05 | 0x15 | 0x42 | 0x43 | 0x52 | 0x53 | 0x62 | 0x63 | 0xc5 | 0xd5 => Some(Access::Change),
        0x25 | 0x35 | 0x45 | 0x55 | 0x65 | 0x85 | 0x95 | 0xa6..=0xaf | 0xb5 | 0xc0 | 0xe5 => Some(Access::Read),
        0x75 | 0x86..=0x8f | 0xd0 | 0xf5 => Some(Access::Write),
        _ => None,
    }
}

/// The same for the address of a bit.
fn bit(opcode: u8) -> Option<Access> {
    match opcode {
        0x10 | 0xb2 => Some(Access::Change),
        0x20 | 0x30 | 0x72 | 0x82 | 0xa0 | 0xa2 | 0xb0 => Some(Access::Read),
        0x92 | 0xc2 | 0xd2 => Some(Access::Write),
        _ => None,
    }
}

/// The same for the byte whose address R0 or R1 has.
fn indirect(opcode: u8) -> Option<Access> {
    match opcode {
        _ if opcode & 0x0e != 0x06 => None,
        0x00..=0x1f | 0xc0..=0xdf => Some(Access::Change),
        0x70..=0x7f | 0xa0..=0xaf | 0xf0..=0xff => Some(Access::Write),
        _ => Some(Access::Read),
    }
}

/// What the next instruction does with variables, as far as its operands and the values of the registers tell.
fn uses(state: &State, machine: &Machine, layout: &Layout) -> Vec<(Place, Access)> {
    let byte = |offset| machine.byte(state.pc.wrapping_add(offset)).unwrap_or(0);
    let [opcode, second, third] = [0, 1, 2].map(byte);
    let mut uses = Vec::new();
    let mut add = |memory, address: Option<u16>, access: Option<Access>| {
        uses.extend(address.zip(access).map(|(address, access)| ((memory, address), access)));
    };
    let below_0x80 = |address: u8| (address < 0x80).then_some(address.into());
    add(Memory::Data, below_0x80(second), direct(opcode));
    add(Memory::Data, below_0x80(third), (opcode == 0x85).then_some(Access::Write));
    add(Memory::Bit, below_0x80(second), bit(opcode));
    add(Memory::Data, state.value(opcode & 1).map(u16::from), indirect(opcode));
    let external = match opcode {
        0xe0 => Some(Access::Read),
        0xf0 => Some(Access::Write),
        _ => None,
    };
    add(Memory::Xdata, state.dptr(), external);

    let immediate = match opcode {
        0x43 | 0x53 | 0x63 | 0x75 => Some(2),
        0x24 | 0x34 | 0x44 | 0x54 | 0x64 | 0x74 | 0x76..=0x7f | 0x90 | 0x94 | 0xb4 | 0xb6..=0xbf => Some(1),
        _ => None,
    };
    let variable = immediate.and_then(|offset| layout.address_of(state.pc.wrapping_add(offset)));
    if let Some(variable) = variable
        && !is_for_operand(state.pc, machine)
    {
        uses.push((variable, Access::Address));
    }
    uses
}

/// Whether the instruction at `at` loads DPTR, R0 or R1 only to have the operand of an instruction soon after it.
fn is_for_operand(mut at: u16, machine: &Machine) -> bool {
    /// Instructions between the two at most.
    const DISTANCE: usize = 16;
    let byte = |at: u16| machine.byte(at).unwrap_or(0);
    let first = byte(at);
    if !matches!(first, 0x78 | 0x79 | 0x90) {
        return false;
    }
    for _ in 0..DISTANCE {
        at = at.wrapping_add(length(byte(at)));
        let opcode = byte(at);
        let names = |register: u8| {
            let is_second = direct(opcode).is_some() && byte(at.wrapping_add(1)) == register;
            is_second || opcode == 0x85 && byte(at.wrapping_add(2)) == register
        };
        let (is_operand, is_used) = match first {
            0x90 => (matches!(opcode, 0xe0 | 0xf0), names(0x82) || names(0x83) || opcode == 0x93),
            _ => {
                let register = first & 1;
                let is_operand = indirect(opcode).is_some() && opcode & 1 == register;
                // `inc` leaves it a pointer.
                let is_used = opcode & 0x0f == 8 | register && opcode & 0xf0 != 0;
                (is_operand, is_used || names(register) || matches!(opcode, 0xe2 | 0xe3 | 0xf2 | 0xf3))
            }
        };
        let goes_on = !matches!(
            opcode,
            0x02 | 0x10 | 0x12 | 0x20 | 0x22 | 0x30 | 0x32 | 0x40 | 0x50 | 0x60 | 0x70 | 0x73 | 0x80 | 0xb4
                ..=0xbf | 0xd5 | 0xd8..=0xdf
        ) && opcode & 0x1f != 0x01
            && opcode & 0x1f != 0x11;
        if is_operand || is_used || !goes_on {
            return is_operand;
        }
    }
    false
}
