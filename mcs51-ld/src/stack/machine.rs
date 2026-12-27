//! An 8051 that follows only what decides where the stack pointer goes.
//!
//! The runtime library, and code that compilers make, compute the stack pointer: they add the size of a frame, take
//! arguments off the stack in a loop, or keep it in a register over a call. So this knows of every byte in a register or
//! in internal RAM whether it is a constant, an address in the stack, or what it was when the function began.
//!
//! It relies on three things that it cannot see. A write through a pointer changes neither a return address nor a register
//! that the program has saved. A handler of an interrupt restores the registers. It can change every variable. And an
//! address of code that the program takes from a variable is not a return address that it has saved there.

use std::collections::{BTreeMap, BTreeSet};

use super::search::Why;
use crate::elf::Chunk;
use crate::profile::Span;

const SP: u8 = 0x81;
const DPL: u8 = 0x82;
const DPH: u8 = 0x83;
const PSW: u8 = 0xd0;
const A: u8 = 0xe0;
const B: u8 = 0xf0;

/// The two bits of PSW that select the bank of R0 to R7.
const BANK: u8 = 0x18;

/// What is known of a byte. Places in the stack count from the stack pointer at the beginning of the function: the
/// return address is at 0 (its high byte) and at -1, arguments are below.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Byte {
    /// From a variable, or made from other such bytes.
    Unknown,
    /// Not known either, but a part of a return address may be in it, or something else that only the caller knows.
    Obscure,
    Constant(u8),
    /// A half of the address behind a call. Unlike a constant, it survives a write through a pointer.
    ReturnAddress(u8),
    /// A constant on the stack, unless a write through a pointer has changed it since. If a `ret` takes it, it is a half
    /// of an address that the program has put there, and none has.
    Pushed(u8),
    /// Something that is not known, and this added to it.
    Sum(u8),
    /// One of the bytes in CODE from this address on.
    Listed(u16),
    /// The address of this place in the stack.
    Address(i16),
    /// The address of some place in the stack.
    AnyAddress,
    /// What was at this direct address at the beginning.
    Direct(u8),
    /// What was at this place in the stack at the beginning. The place is 0 or less.
    Stacked(i16),
}

use Byte::*;

impl Byte {
    fn join(self, other: Byte, registers: Span) -> Byte {
        match (self, other) {
            _ if self == other => self,
            (Address(_) | AnyAddress, Address(_) | AnyAddress) => AnyAddress,
            (Constant(a) | Pushed(a), Constant(b) | Pushed(b)) if a == b => Pushed(a),
            _ if self.is_from_variable(registers) && other.is_from_variable(registers) => Unknown,
            _ => Obscure,
        }
    }

    pub fn value(self) -> Option<u8> {
        match self {
            Constant(value) | ReturnAddress(value) => Some(value),
            _ => None,
        }
    }

    /// A half of the address that a `ret` takes from the stack.
    pub fn returned(self) -> Option<u8> {
        if let Pushed(value) = self { Some(value) } else { self.value() }
    }

    /// Whether this can be a half of an address in a variable. What a register had at the beginning is a matter of the
    /// caller. The compiler uses the bytes `registers` like registers.
    pub fn is_from_variable(self, registers: Span) -> bool {
        match self {
            Unknown | Constant(_) | Pushed(_) | Listed(_) => true,
            Direct(address) => is_variable(address, registers),
            Obscure | ReturnAddress(_) | Sum(_) | Address(_) | AnyAddress | Stacked(_) => false,
        }
    }

    /// The result of an operation on values that are known.
    fn with(self, other: Byte, operation: impl FnOnce(u8, u8) -> u8) -> Byte {
        match (self.value(), other.value()) {
            (Some(a), Some(b)) => Constant(operation(a, b)),
            _ => self.changed(other),
        }
    }

    /// The result of an operation that nobody follows.
    fn changed(self, other: Byte) -> Byte {
        let is_plain = |byte| matches!(byte, Unknown | Constant(_) | Pushed(_) | Listed(_));
        if is_plain(self) && is_plain(other) { Unknown } else { Obscure }
    }

    fn plus(self, other: Byte) -> Byte {
        match (self, other) {
            (_, Constant(0)) => self,
            (Address(place), Constant(n)) | (Constant(n), Address(place)) => Address(place + i16::from(n)),
            (AnyAddress, Constant(_)) | (Constant(_), AnyAddress) => AnyAddress,
            (Unknown | Obscure | Direct(_) | Stacked(_) | Listed(_), Constant(n)) => Sum(n),
            _ => self.with(other, u8::wrapping_add),
        }
    }

    fn minus(self, other: Byte) -> Byte {
        match (self, other) {
            (Address(place), Constant(n)) => Address(place - i16::from(n)),
            (AnyAddress, Constant(_)) => AnyAddress,
            _ => self.with(other, u8::wrapping_sub),
        }
    }

    /// What stays known in a place that others can write to. See the assumptions at the top.
    fn shared(self) -> Byte {
        match self {
            Constant(_) | Pushed(_) | Listed(_) => Unknown,
            Sum(_) => Obscure,
            _ => self,
        }
    }

    /// The same for a place in the stack.
    fn stacked(self) -> Byte {
        if let Constant(value) | Pushed(value) = self { Pushed(value) } else { self.shared() }
    }

    /// A byte that an instruction other than `ret` takes from the stack.
    fn loaded(self) -> Byte {
        if let Pushed(_) = self { Unknown } else { self }
    }
}

/// Whether the direct `address` is neither a register nor one of `registers`, which the compiler uses like these. In the
/// banks 1 to 3 there can be variables.
fn is_variable(address: u8, registers: Span) -> bool {
    (0x08..0x80).contains(&address) && !(registers.start..registers.end).contains(&address.into())
}

/// What stays the same while the program runs.
#[derive(Clone, Copy)]
pub struct Machine<'a> {
    pub code: &'a [Chunk],
    /// The places in internal RAM that the compiler uses like registers.
    pub registers: Span,
    /// The SFRs that set the priorities of the interrupts.
    pub priority_registers: &'a [u8],
}

impl Machine<'_> {
    pub fn byte(&self, address: u16) -> Result<u8, Why> {
        let at = |chunk: &Chunk| chunk.bytes.get(u32::from(address).checked_sub(chunk.address)? as usize).copied();
        self.code.iter().find_map(at).ok_or(Why::NoProgram)
    }

    /// Whether the instruction at `address` sets the priority of an interrupt.
    pub fn sets_priority(&self, address: u16) -> bool {
        let register =
            self.byte(address).and_then(|opcode| written_register(opcode, |n| self.byte(address.wrapping_add(n))));
        matches!(register, Ok(Some(register)) if self.priority_registers.contains(&register))
    }

    /// Whether the instruction at `at` calls the function that it names.
    pub fn is_call(&self, at: u16) -> bool {
        self.byte(at).is_ok_and(|opcode| opcode == 0x12 || opcode & 0x1f == 0x11)
    }

    /// Whether the instruction at `at` is a jump, and `next` the one behind it.
    pub fn goes_over(&self, at: u16, next: u16) -> bool {
        self.byte(at).is_ok_and(|opcode| {
            (matches!(opcode, 0x02 | 0x80) || opcode & 0x1f == 0x01) && at.wrapping_add(length(opcode)) == next
        })
    }

    /// Where a jump goes that takes the halves of its address from one table each. The two tables are next to each
    /// other, so their distance is their size. `None` if they are not: pointers are in one table, half beside half.
    fn split_table(&self, high: u16, low: u16) -> Option<Vec<u16>> {
        let byte = |at: u16| self.byte(at).ok();
        let entry = |i| Some(u16::from_be_bytes([byte(high.wrapping_add(i))?, byte(low.wrapping_add(i))?]));
        let size = high.abs_diff(low);
        if size < 2 { None } else { (0..size).map(entry).collect() }
    }

    /// Those of the places `address_taken` that are tables of jumps, or that a table of addresses is for. A program uses
    /// their addresses, but only for jumps within a function.
    pub fn labels(&self, address_taken: &[u16]) -> BTreeSet<u16> {
        let is_taken = |place: &u16| address_taken.contains(place);
        let jumps = self.code.iter().flat_map(|chunk| {
            let jumps = chunk.bytes.iter().enumerate().filter(|(_, byte)| **byte == 0x73);
            jumps.map(|(i, _)| (chunk.address as usize + i) as u16)
        });
        let (mut labels, mut tables, mut functions) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        for (at, state) in jumps.flat_map(|at| self.before(at).map(move |state| (at, state))) {
            let [high, low, offset] = [DPH, DPL, A].map(|register| state.read(Place::Direct(register)));
            match (high, low, offset.value()) {
                (Listed(high), Listed(low), _) => {
                    // `before` can be wrong. In a table that is none there are places whose address nobody takes.
                    let table = self.split_table(high, low).filter(|table| table.iter().all(is_taken));
                    labels.extend(table.into_iter().flatten());
                }
                (Constant(high), Constant(low), offset) => {
                    let jumps = if offset.is_none() { &mut tables } else { &mut functions };
                    jumps.insert((at, u16::from_be_bytes([high, low])));
                }
                _ => {}
            }
        }
        let tables = tables.difference(&functions).map(|(_, table)| *table);
        labels.extend(tables.filter(|table| is_taken(table) && !self.jumps(*table).is_empty()));
        labels
    }

    /// What is known at `at` if the program comes there from one of the bytes before it. It is not known in which ones an
    /// instruction begins.
    fn before(&self, at: u16) -> impl Iterator<Item = State> {
        /// Bytes that code takes at most to look an address up in a table.
        const LOOKUP: u16 = 20;
        (1..=LOOKUP).filter_map(move |back| {
            let mut state = State::new(at.wrapping_sub(back), self.registers);
            let caller = Caller { base: 0, is_program: false };
            while state.pc < at && matches!(state.step(self, &caller), Ok(Next::On)) {}
            (state.pc == at).then_some(state)
        })
    }

    /// Where a table of jumps at `table` leads. Its entries are one behind the other and of one size, as an index needs
    /// them. Empty if there is no jump.
    fn jumps(&self, table: u16) -> Vec<u16> {
        let is_jump = |opcode: u8| opcode == 0x02 || opcode == 0x80 || opcode & 0x1f == 0x01;
        let entry = |at: u16| {
            let opcode = self.byte(at).ok().filter(|opcode| is_jump(*opcode))?;
            let next = at.wrapping_add(length(opcode));
            let low = self.byte(at.wrapping_add(1)).ok()?;
            let target = match opcode {
                0x02 => u16::from_be_bytes([low, self.byte(at.wrapping_add(2)).ok()?]),
                0x80 => relative(next, low),
                _ => in_page(next, opcode, low),
            };
            Some((length(opcode), next, target))
        };
        let mut targets = Vec::new();
        let (mut at, mut size) = (table, None);
        while let Some((_, next, target)) = entry(at).filter(|(length, ..)| length == size.get_or_insert(*length)) {
            targets.push(target);
            at = next;
        }
        targets
    }
}

/// The number of bytes of an instruction.
pub fn length(opcode: u8) -> u16 {
    match opcode {
        0x02 | 0x12 | 0x10 | 0x20 | 0x30 | 0x43 | 0x53 | 0x63 | 0x75 | 0x85 | 0x90 | 0xb4..=0xbf | 0xd5 => 3,
        0x24 | 0x34 | 0x44 | 0x54 | 0x64 | 0x74 | 0x94 => 2,
        0x05 | 0x15 | 0x25 | 0x35 | 0x45 | 0x55 | 0x65 | 0x95 | 0xc5 | 0xe5 | 0xf5 => 2,
        0x40 | 0x50 | 0x60 | 0x70 | 0x80 | 0xd8..=0xdf | 0xc0 | 0xd0 => 2,
        0x42 | 0x52 | 0x62 | 0x72 | 0x82 | 0x92 | 0xa0 | 0xa2 | 0xb0 | 0xb2 | 0xc2 | 0xd2 => 2,
        0x76..=0x7f | 0x86..=0x8f | 0xa6..=0xaf => 2,
        _ if opcode & 0x0f == 1 => 2,
        _ => 1,
    }
}

/// The direct address that an instruction writes to, as a byte or as a bit. The instructions that write to A, B, DPTR,
/// PSW or SP without naming the address do not count. `operand` gives the bytes behind the opcode, which is number 0.
fn written_register(opcode: u8, operand: impl Fn(u16) -> Result<u8, Why>) -> Result<Option<u8>, Why> {
    Ok(match opcode {
        0x05 | 0x15 | 0x42 | 0x43 | 0x52 | 0x53 | 0x62 | 0x63 | 0x75 | 0x86..=0x8f | 0xc5 | 0xd0 | 0xd5 | 0xf5 => {
            Some(operand(1)?)
        }
        0x85 => Some(operand(2)?),
        0x10 | 0x92 | 0xb2 | 0xc2 | 0xd2 => Some(operand(1)?).filter(|bit| *bit >= 0x80).map(|bit| bit & 0xf8),
        _ => None,
    })
}

fn relative(next: u16, offset: u8) -> u16 {
    next.wrapping_add_signed(i16::from(offset as i8))
}

fn in_page(next: u16, opcode: u8, low: u8) -> u16 {
    next & 0xf800 | u16::from(opcode >> 5) << 8 | u16::from(low)
}

/// The function that an instruction belongs to.
pub struct Caller {
    /// The stack pointer at its beginning.
    pub base: i16,
    /// This is the program itself. Only a program may give the stack pointer a fixed value.
    pub is_program: bool,
}

/// Where the program goes after an instruction.
pub enum Next {
    /// The next instruction in memory.
    On,
    /// One of these addresses.
    To(Vec<u16>),
    /// A call of this address. The return address is on the stack.
    Call(u16),
    /// To the address of these two bytes, high and low, which came from the stack or from DPTR. It can be a return.
    Back(Byte, Byte),
    /// To the address of these two bytes, high and low, by `jmp @a+dptr`. What the machine code shows of them is not
    /// enough, but there can be a record of the call.
    Pointer(Byte, Byte),
}

/// The operand of an instruction.
#[derive(Clone, Copy)]
enum Place {
    Direct(u8),
    Register(u8),
    /// `@r0` or `@r1`.
    Behind(u8),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub pc: u16,
    /// Counted from the beginning of the function.
    pub sp: i16,
    /// By direct address. Of the special function registers only A, B, DPTR and the bank bits of PSW are known.
    direct: [Byte; 256],
    /// Places in the stack that the function has written.
    stack: BTreeMap<i16, Byte>,
    carry: Option<bool>,
    /// A pointer wrote to a place that is not known, so constants in RAM and arguments may have changed.
    pub scattered: bool,
    /// The value that a program, not a function, gave the stack pointer. `sp` counts from there.
    pub start: Option<u8>,
    /// Those of [`Machine`].
    registers: Span,
}

impl State {
    /// The beginning of the function at `pc`, called by whoever.
    pub fn new(pc: u16, registers: Span) -> State {
        let direct = std::array::from_fn(|address| match address as u8 {
            address @ (..=0x7f | DPL | DPH | PSW | A | B) => Direct(address),
            _ => Unknown,
        });
        State { pc, sp: 0, direct, stack: BTreeMap::new(), carry: None, scattered: false, start: None, registers }
    }

    /// Puts the return address, high and low, at its place in the stack.
    pub fn called_from(mut self, back: [Byte; 2]) -> State {
        self.stack.extend([0, -1].into_iter().zip(back));
        self
    }

    /// What DPTR has, if that is known.
    pub fn dptr(&self) -> Option<u16> {
        let [high, low] = [DPH, DPL].map(|register| self.read(Place::Direct(register)).value());
        Some(u16::from_be_bytes([high?, low?]))
    }

    /// The same for the register of this number.
    pub fn value(&self, register: u8) -> Option<u8> {
        self.read(Place::Register(register)).value()
    }

    /// The same state at another place of the program.
    pub fn moved_to(&self, pc: u16) -> State {
        State { pc, ..self.clone() }
    }

    /// Takes in another state at the same place of the program with the same stack pointer. False if it says nothing
    /// new.
    pub fn join(&mut self, other: &State) -> bool {
        let before = self.clone();
        for (mine, other) in self.direct.iter_mut().zip(&other.direct) {
            *mine = mine.join(*other, self.registers);
        }
        for place in before.stack.keys().chain(other.stack.keys()) {
            self.stack.insert(*place, before.stacked(*place).join(other.stacked(*place), self.registers));
        }
        if self.carry != other.carry {
            self.carry = None;
        }
        self.scattered |= other.scattered;
        *self != before
    }

    /// Continues behind a call, or a jump, to a function that began with the present state and ended with `end`.
    pub fn after(&self, end: &State) -> State {
        let base = self.sp;
        let mut before = self.clone();
        if end.scattered {
            before.scatter();
        }
        if before.register(0) != Some(0) {
            // The function calls the registers of this bank by the addresses of another one.
            before.forget_banks();
        }
        let translate = |byte: Byte| match byte {
            Address(place) => Address(base + place),
            Stacked(place) => before.stacked(base + place),
            // The program may read the other bits of PSW.
            Direct(PSW) => Obscure,
            Direct(address) => before.direct[usize::from(address)],
            byte => byte,
        };
        let mut next = before.clone();
        for (address, byte) in end.direct.iter().enumerate() {
            if *byte != Direct(address as u8) {
                next.direct[address] = translate(*byte).loaded();
            }
        }
        for (place, byte) in &end.stack {
            next.stack.insert(base + place, translate(*byte));
        }
        next.carry = end.carry;
        next.set_place(base + end.sp);
        next
    }

    /// The byte at a place in the stack.
    pub fn stacked(&self, place: i16) -> Byte {
        match self.stack.get(&place) {
            Some(byte) => *byte,
            None if place > 0 || self.start.is_some() || self.scattered && place < -1 => Obscure,
            None => Stacked(place),
        }
    }

    /// A place above the stack pointer has no contents: an interrupt may change it at any time.
    fn set_place(&mut self, sp: i16) {
        self.sp = sp;
        self.stack.split_off(&(sp + 1));
    }

    fn set_sp(&mut self, value: Byte, is_program: bool) -> Result<(), Why> {
        match value {
            Address(place) => self.set_place(place),
            Constant(value) if is_program => {
                if self.start.is_none() {
                    // The places count from here now.
                    self.start = Some(value);
                    self.sp = 0;
                    self.stack.clear();
                    self.direct.iter_mut().for_each(|byte| {
                        if let Address(_) = byte {
                            *byte = AnyAddress;
                        }
                    });
                }
                self.set_place(i16::from(value) - i16::from(self.start.unwrap_or(value)));
            }
            _ => return Err(Why::StackPointer),
        }
        Ok(())
    }

    fn push(&mut self, byte: Byte) {
        self.sp += 1;
        self.stack.insert(self.sp, byte);
    }

    pub fn pop(&mut self) -> Byte {
        let byte = self.stacked(self.sp);
        self.set_place(self.sp - 1);
        byte
    }

    /// Goes on after other tasks have run. The stack, the register bank and the byte `kept` are the same as before,
    /// nothing else is.
    pub fn resume(&mut self, kept: Option<u8>) {
        self.scatter_stack();
        let before = std::mem::replace(&mut self.direct, [Unknown; 256]);
        for address in [Some(PSW), kept].into_iter().flatten().map(usize::from) {
            self.direct[address] = before[address];
        }
        self.carry = None;
    }

    /// Goes on after a function that is not in the image. It knows nothing of the places that the compiler uses like
    /// registers, so it does not change them.
    pub fn leave_image(&mut self) {
        let before = self.direct;
        self.resume(None);
        let registers = self.registers.start as usize..self.registers.end as usize;
        self.direct[registers.clone()].copy_from_slice(&before[registers]);
    }

    /// A pointer writes to some place in the stack.
    fn scatter_stack(&mut self) {
        self.stack.values_mut().for_each(|byte| *byte = byte.stacked());
        self.scattered = true;
    }

    /// Something writes to a register, but it is not known which one.
    fn forget_banks(&mut self) {
        for byte in &mut self.direct[..0x20] {
            *byte = if byte.is_from_variable(self.registers) { Unknown } else { Obscure };
        }
    }

    fn scatter(&mut self) {
        self.scatter_stack();
        self.direct[..0x80].iter_mut().for_each(|byte| *byte = byte.shared());
    }

    /// The direct address of register `number`.
    fn register(&self, number: u8) -> Option<u8> {
        match self.direct[usize::from(PSW)] {
            Constant(value) => Some(value & BANK | number),
            // Every function runs in the same bank unless it says otherwise. Which one it is does not matter as long
            // as nothing mixes the names of the registers with their addresses.
            Direct(PSW) => Some(number),
            _ => None,
        }
    }

    /// The place in the stack that a pointer means. An offset to an argument looks like one above the stack.
    fn place(&self, place: i16) -> i16 {
        if place > self.sp { place - 0x100 } else { place }
    }

    fn read(&self, place: Place) -> Byte {
        match place {
            Place::Direct(SP) => Address(self.sp),
            // Only the bank bits are known, but reading gives all of them.
            Place::Direct(PSW) if self.direct[usize::from(PSW)] != Direct(PSW) => Obscure,
            Place::Direct(address) => self.direct[usize::from(address)],
            Place::Register(number) => self.register(number).map_or(Obscure, |r| self.direct[usize::from(r)]),
            Place::Behind(number) => match self.read(Place::Register(number)) {
                Constant(address @ ..0x80) => self.direct[usize::from(address)],
                // An argument that nobody has followed is a variable like any other.
                Address(place) => match self.stacked(self.place(place)) {
                    Obscure if !self.stack.contains_key(&self.place(place)) => Unknown,
                    byte => byte.loaded(),
                },
                _ => Unknown,
            },
        }
    }

    fn write(&mut self, place: Place, value: Byte, caller: &Caller) -> Result<(), Why> {
        match place {
            Place::Direct(SP) => return self.set_sp(value, caller.is_program),
            Place::Direct(address) if is_variable(address, self.registers) => {
                self.direct[usize::from(address)] = value.shared();
            }
            Place::Direct(PSW) => {
                self.direct[usize::from(PSW)] = value;
                self.carry = value.value().map(|value| value & 0x80 != 0);
            }
            Place::Direct(address @ (..=0x7f | DPL | DPH | A | B)) => self.direct[usize::from(address)] = value,
            Place::Direct(_) => {}
            Place::Register(number) => match self.register(number) {
                Some(address) => self.direct[usize::from(address)] = value,
                None => self.forget_banks(),
            },
            Place::Behind(number) => match self.read(Place::Register(number)) {
                Constant(address @ ..0x80) => return self.write(Place::Direct(address), value, caller),
                Constant(_) => {}
                Address(place) => {
                    self.stack.insert(self.place(place), value.stacked());
                }
                AnyAddress => self.scatter_stack(),
                _ => self.scatter(),
            },
        }
        Ok(())
    }

    /// Changes a single bit.
    fn write_bit(&mut self, bit: u8, value: Option<bool>) -> Next {
        let address = if bit < 0x80 { 0x20 + bit / 8 } else { bit & 0xf8 };
        let mask = 1 << (bit % 8);
        match address {
            PSW if mask == 0x80 => self.carry = value,
            PSW if mask & BANK == 0 => {}
            PSW => {
                let old = match self.direct[usize::from(PSW)] {
                    Direct(PSW) => Constant(0),
                    byte => byte,
                };
                self.direct[usize::from(PSW)] = match value {
                    Some(true) => old.with(old, |old, _| old | mask),
                    Some(false) => old.with(old, |old, _| old & !mask),
                    None => Unknown,
                };
            }
            ..0x30 | A | B => {
                let old = self.direct[usize::from(address)];
                self.direct[usize::from(address)] = old.changed(old);
            }
            // The bits of other registers. SP has none.
            _ => {}
        }
        Next::On
    }

    /// Runs the instruction at `pc`.
    pub fn step(&mut self, machine: &Machine, caller: &Caller) -> Result<Next, Why> {
        let opcode = machine.byte(self.pc)?;
        let length = length(opcode);
        let mut operands = [0; 2];
        for (operand, offset) in operands.iter_mut().zip(1..length) {
            *operand = machine.byte(self.pc.wrapping_add(offset))?;
        }
        self.pc = self.pc.wrapping_add(length);

        let [second, third] = operands;
        let row = opcode >> 4;
        let accumulator = Place::Direct(A);
        // What the low half of most opcodes names. Column 4 is A or a constant.
        let place = match opcode & 0x0f {
            0x05 => Place::Direct(second),
            0x06 | 0x07 => Place::Behind(opcode & 1),
            _ => Place::Register(opcode & 7),
        };
        let a = self.read(accumulator);

        let next = match opcode {
            0x00 | 0xf0 | 0xf2 | 0xf3 => Next::On,

            // Jumps and calls.
            0x02 => Next::To(vec![u16::from_be_bytes(operands)]),
            0x12 => self.call(u16::from_be_bytes(operands)),
            0x01 | 0x21 | 0x41 | 0x61 | 0x81 | 0xa1 | 0xc1 | 0xe1 => Next::To(vec![in_page(self.pc, opcode, second)]),
            0x11 | 0x31 | 0x51 | 0x71 | 0x91 | 0xb1 | 0xd1 | 0xf1 => self.call(in_page(self.pc, opcode, second)),
            0x22 | 0x32 => {
                let high = self.pop();
                Next::Back(high, self.pop())
            }
            0x73 => {
                let table = [DPH, DPL].map(|register| self.read(Place::Direct(register)));
                match (table.map(Byte::value), a.value()) {
                    ([Some(_), Some(_)], Some(0)) => Next::Back(table[0], table[1]),
                    ([Some(high), Some(low)], Some(offset)) => {
                        Next::To(vec![u16::from_be_bytes([high, low]).wrapping_add(offset.into())])
                    }
                    ([Some(high), Some(low)], None) => match machine.jumps(u16::from_be_bytes([high, low])) {
                        targets if targets.is_empty() => Next::Pointer(Obscure, Obscure),
                        targets => Next::To(targets),
                    },
                    (_, Some(0)) => match table {
                        [Stacked(_), Stacked(_)] => Next::Back(table[0], table[1]),
                        [Listed(high), Listed(low)] => match machine.split_table(high, low) {
                            Some(targets) => Next::To(targets),
                            None => Next::Pointer(table[0], table[1]),
                        },
                        [high, low] => Next::Pointer(high, low),
                    },
                    _ => Next::Pointer(Obscure, Obscure),
                }
            }

            // Branches.
            0x10 => {
                self.write_bit(second, None);
                self.branch(third, None)
            }
            0x20 | 0x30 => self.branch(third, None),
            0x40 | 0x50 => self.branch(second, self.carry.map(|carry| carry == (row == 4))),
            0x60 | 0x70 => self.branch(second, a.value().map(|a| (a == 0) == (row == 6))),
            0x80 => self.branch(second, Some(true)),
            0xb4..=0xbf => {
                let (left, right) = match opcode {
                    0xb4 => (a, Constant(second)),
                    0xb5 => (a, self.read(place)),
                    _ => (self.read(place), Constant(second)),
                };
                // The carry is that of `left - right`.
                self.carry = match (left.value(), right.value()) {
                    (Some(left), Some(right)) => Some(left < right),
                    (_, Some(0)) => Some(false),
                    _ => None,
                };
                self.branch(third, left.minus(right).value().map(|difference| difference != 0))
            }
            0xd5 | 0xd8..=0xdf => {
                let left = self.read(place).minus(Constant(1));
                self.write(place, left, caller)?;
                self.branch(if opcode == 0xd5 { third } else { second }, left.value().map(|left| left != 0))
            }

            // The stack.
            0xc0 => {
                self.push(Obscure);
                // `push sp` pushes the new value.
                let byte = self.read(Place::Direct(second));
                self.stack.insert(self.sp, byte);
                Next::On
            }
            0xd0 => {
                let byte = self.pop().loaded();
                self.write(Place::Direct(second), byte, caller)?;
                Next::On
            }

            // Arithmetic.
            0x04..=0x0f | 0x14..=0x1f => {
                let place = if opcode & 0x0f == 4 { accumulator } else { place };
                let old = self.read(place);
                self.write(place, if row == 0 { old.plus(Constant(1)) } else { old.minus(Constant(1)) }, caller)?;
                Next::On
            }
            0x24..=0x2f | 0x34..=0x3f | 0x94..=0x9f => {
                let right = if opcode & 0x0f == 4 { Constant(second) } else { self.read(place) };
                let carry = match self.carry {
                    _ if row == 2 => Constant(0),
                    Some(carry) => Constant(carry.into()),
                    None => Unknown,
                };
                self.set_a(match if row == 9 { a.minus(right).minus(carry) } else { a.plus(right).plus(carry) } {
                    // A function releases n bytes by adding 256 less n. It has never 256 bytes of its own: it could not
                    // address them.
                    Address(place) if place - caller.base >= 0x100 => Address(place - 0x100),
                    sum => sum,
                });
                self.carry = None;
                Next::On
            }
            0x42..=0x4f | 0x52..=0x5f | 0x62..=0x6f => {
                let (place, right) = match opcode & 0x0f {
                    2 => (Place::Direct(second), a),
                    3 => (Place::Direct(second), Constant(third)),
                    4 => (accumulator, Constant(second)),
                    _ => (accumulator, self.read(place)),
                };
                let result = self.read(place).with(right, |left, right| match row {
                    4 => left | right,
                    5 => left & right,
                    _ => left ^ right,
                });
                self.write(place, result, caller)?;
                Next::On
            }
            0x03 => self.set_a(a.with(a, |a, _| a.rotate_right(1))),
            0x23 => self.set_a(a.with(a, |a, _| a.rotate_left(1))),
            0xc4 => self.set_a(a.with(a, |a, _| a.rotate_left(4))),
            0xf4 => self.set_a(a.with(a, |a, _| !a)),
            0xe4 => self.set_a(Constant(0)),
            0x13 | 0x33 | 0xd4 => {
                self.carry = None;
                self.set_a(a.changed(a))
            }
            0x84 | 0xa4 => {
                self.carry = Some(false);
                let result = a.changed(self.read(Place::Direct(B)));
                self.write(Place::Direct(B), result, caller)?;
                self.set_a(result)
            }

            // Bits.
            0x72 | 0x82 | 0xa0 | 0xa2 | 0xb0 => {
                self.carry = None;
                Next::On
            }
            0x92 => self.write_bit(second, self.carry),
            0xb2 => self.write_bit(second, None),
            0xc2 => self.write_bit(second, Some(false)),
            0xd2 => self.write_bit(second, Some(true)),
            0xb3 => {
                self.carry = self.carry.map(|carry| !carry);
                Next::On
            }
            0xc3 | 0xd3 => {
                self.carry = Some(row == 0x0d);
                Next::On
            }

            // Moves.
            0x74 => self.set_a(Constant(second)),
            0x75..=0x7f => {
                self.write(place, Constant(if opcode == 0x75 { third } else { second }), caller)?;
                Next::On
            }
            0x85..=0x8f => {
                let to = Place::Direct(if opcode == 0x85 { third } else { second });
                self.write(to, self.read(place), caller)?;
                Next::On
            }
            0x90 => {
                self.write(Place::Direct(DPH), Constant(second), caller)?;
                self.write(Place::Direct(DPL), Constant(third), caller)?;
                Next::On
            }
            0xa3 => {
                let [high, low] = [DPH, DPL].map(|register| self.read(Place::Direct(register)));
                let bytes = match (high.value(), low.value()) {
                    (Some(high), Some(low)) => {
                        u16::from_be_bytes([high, low]).wrapping_add(1).to_be_bytes().map(Constant)
                    }
                    _ => [high.changed(low); 2],
                };
                for (register, byte) in [DPH, DPL].into_iter().zip(bytes) {
                    self.write(Place::Direct(register), byte, caller)?;
                }
                Next::On
            }
            0xa6..=0xaf => {
                self.write(place, self.read(Place::Direct(second)), caller)?;
                Next::On
            }
            0xc5..=0xcf => {
                let old = self.read(place);
                self.write(place, a, caller)?;
                self.set_a(old)
            }
            // Half of a byte.
            0xd6 | 0xd7 => {
                let result = a.changed(self.read(place));
                self.write(place, result, caller)?;
                self.set_a(result)
            }
            0xe5..=0xef => self.set_a(self.read(place)),
            0xf5..=0xff => {
                self.write(place, a, caller)?;
                Next::On
            }
            0x83 | 0x93 => {
                let table = if row == 8 {
                    Some(self.pc)
                } else {
                    match [DPH, DPL].map(|register| self.read(Place::Direct(register)).value()) {
                        [Some(high), Some(low)] => Some(u16::from_be_bytes([high, low])),
                        _ => None,
                    }
                };
                self.set_a(match (table, a.value(), a) {
                    (None, ..) => Unknown,
                    (Some(table), Some(index), _) => {
                        machine.byte(table.wrapping_add(index.into())).map_or(Unknown, Constant)
                    }
                    (Some(table), None, Sum(offset)) => Listed(table.wrapping_add(offset.into())),
                    (Some(table), None, _) => Listed(table),
                })
            }
            0xe0 | 0xe2 | 0xe3 => self.set_a(Unknown),
            0xa5 => return Err(Why::NoInstruction),
        };
        Ok(next)
    }

    fn set_a(&mut self, value: Byte) -> Next {
        self.direct[usize::from(A)] = value;
        Next::On
    }

    fn call(&mut self, target: u16) -> Next {
        let [high, low] = self.pc.to_be_bytes();
        self.push(ReturnAddress(low));
        self.push(ReturnAddress(high));
        Next::Call(target)
    }

    fn branch(&self, offset: u8, taken: Option<bool>) -> Next {
        let target = relative(self.pc, offset);
        match taken {
            Some(true) => Next::To(vec![target]),
            Some(false) => Next::To(vec![self.pc]),
            None => Next::To(vec![self.pc, target]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Notes whether the program writes to IP.
    struct Ip(bool);

    impl mcs51_emu::Device for Ip {
        fn write_sfr(&mut self, address: u8, _: u8, _: &mut mcs51_emu::Bus) -> bool {
            self.0 |= address == mcs51_emu::sfr::IP;
            false
        }
    }

    #[test]
    fn the_emulator_agrees_on_what_writes_to_a_register() {
        let mut writes = 0;
        for opcode in (0..=0xff).filter(|opcode| *opcode != 0xa5) {
            // IP as the first and as the second operand, one of its bits, and none of them.
            for operands in [[0xb8, 0x90], [0x90, 0xb8], [0xb9, 0x90], [0x38, 0x39]] {
                let program = [[opcode].as_slice(), &operands].concat();
                let mut emulator = mcs51_emu::Machine::new(Default::default(), Ip(false));
                emulator.load(&mcs51_emu::Image::from_binary(0, &program));
                emulator.bus.sfr[mcs51_emu::sfr::IP] = 0xff; // jbc writes only then
                emulator.step().unwrap();
                let code = [Chunk { address: 0, bytes: program }];
                let machine = Machine { code: &code, registers: Span::new(0x30, 0x48), priority_registers: &[0xb8] };
                assert_eq!(machine.sets_priority(0), emulator.device.0, "{:02x?}", code[0].bytes);
                writes += u32::from(emulator.device.0);
            }
        }
        // 23 opcodes with a first operand, one with a second, and five with a bit, which can also be bit 0 of IP.
        assert_eq!(writes, 23 + 1 + 5 * 2);
    }
}
