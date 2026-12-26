//! Follows machine code through every branch and call to the deepest place of the stack.

use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use super::calls::Records;
use super::machine::Byte::Stacked;
use super::machine::{Byte, Caller, Machine, Next, State};

/// Bytes that a call and an interrupt put on the stack.
const RETURN_ADDRESS: i16 = 2;

/// The opcode of the instruction that ends a handler.
const RETI: u8 = 0x32;

/// Instructions that one walk may follow. The largest functions take some ten thousand.
const PATIENCE: u32 = 200_000;

/// Where the program can go from each `jmp @a+dptr` that takes its address from a pointer.
pub type Pointers = HashMap<u16, BTreeSet<u16>>;

/// Why the depth is not known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// A function calls itself, or others that call it.
    Recursion,
    /// The image has nothing at the address.
    NoProgram,
    /// The opcode that the 8051 does not define.
    NoInstruction,
    /// SP gets a value that the machine code does not tell, or a fixed value after the program has used the stack.
    StackPointer,
    /// A loop puts something on the stack in each round, and its end is not known.
    Growth,
    /// A `ret` goes to an address that no call has put on the stack.
    Return,
    /// Nothing says where a `jmp @a+dptr` goes.
    Jump,
    /// A call through a pointer, but the program takes the address of no function that fits.
    NoFunction,
    /// The code is too complex.
    Patience,
}

impl Why {
    /// Whether the same code can be clear to someone who knows with what values it is called.
    fn depends_on_caller(self) -> bool {
        matches!(self, Why::StackPointer | Why::Growth | Why::Return | Why::Jump)
    }
}

/// The place where the search ended without an answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unknown {
    pub why: Why,
    /// The instruction.
    pub at: u16,
    /// The addresses of the functions that lead there. In a recursion the first one is also the last one.
    pub path: Vec<u16>,
}

/// One function of a chain of calls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// The instruction that calls the next function or, in the last one, reaches the deepest place.
    pub at: u16,
    /// What it has on the stack then, its return address included.
    pub bytes: u16,
}

/// What a function does to the stack, whoever calls it.
struct Function {
    peak: Peak,
    /// The state of the processor when it returns, one for each value that SP can have then.
    ends: Vec<State>,
    /// Those of `Records::interrupts` that it gets to.
    interrupts: BTreeSet<u16>,
    /// It gives the stack pointer a fixed value.
    has_place: bool,
    /// Where it jumps to the start of the program.
    restart: Option<u16>,
    /// It returns with `reti`.
    ends_in_reti: bool,
    /// Where a `reti` ends the handler for the processor, but not the function. From there on every interrupt can come.
    lets_in: Option<u16>,
}

/// The highest place that a function reaches in the stack. Places count as in [`State`].
#[derive(Clone, Default)]
struct Peak {
    height: i16,
    at: u16,
    /// The calls that lead to `at`, if the walk followed them itself.
    calls: Vec<Call>,
    /// The function that goes on from `at` to the peak, and SP before its return address.
    callee: Option<(u16, i16)>,
}

/// A call that a walk follows with the values of the caller, instead of taking what is known of the function.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Call {
    function: u16,
    at: u16,
    /// SP before the return address.
    sp: i16,
    back: u16,
}

/// What a walk begins with.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Nothing has called it, and it may choose the place of its stack.
    Program,
    /// Nothing has called it. Its address was on its stack, and is gone when it runs.
    Task,
    Function,
}

pub struct Search<'a> {
    machine: Machine<'a>,
    /// The start of the program.
    program: u16,
    /// The program gives the stack pointer a fixed value at its start.
    has_place: bool,
    records: &'a Records,
    /// An instruction that sets the priority of an interrupt. What follows the place where a search ended without an
    /// answer is not known.
    pub sets_priority: Option<u16>,
    /// A switch goes where nothing can follow it.
    pub has_lost_switch: bool,
    /// The functions that are done.
    functions: HashMap<u16, Result<Rc<Function>, Unknown>>,
    /// The functions that wait for one that they call, the outermost first.
    open: Vec<u16>,
}

impl<'a> Search<'a> {
    /// `entry` is the start of the program.
    pub fn new(machine: Machine<'a>, entry: u16, records: &'a Records) -> Search<'a> {
        let mut search = Search {
            machine,
            program: entry,
            has_place: false,
            records,
            sets_priority: None,
            has_lost_switch: false,
            functions: HashMap::new(),
            open: Vec::new(),
        };
        records.switches.keys().for_each(|switch| search.look_through(*switch));
        search
    }

    /// Notes what a switch does to the priorities. No walk goes through it, because the stack pointer is not known
    /// there.
    fn look_through(&mut self, switch: u16) {
        let (mut waiting, mut seen) = (vec![switch], BTreeSet::new());
        while let Some(at) = waiting.pop() {
            if !seen.insert(at) {
                continue;
            }
            self.note_priority(at);
            let mut state = State::new(at);
            match state.step(&self.machine, &Caller { base: 0, is_program: false }) {
                Ok(Next::On) | Err(Why::StackPointer) => waiting.push(state.pc),
                Ok(Next::To(targets)) => waiting.extend(targets),
                Ok(Next::Call(target)) => waiting.extend([target, state.pc]),
                Ok(Next::Back(..)) => {}
                Ok(Next::Pointer) | Err(_) => self.has_lost_switch = true,
            }
        }
    }

    fn note_priority(&mut self, at: u16) {
        if self.sets_priority.is_none() && self.machine.sets_priority(at) {
            self.sets_priority = Some(at);
        }
    }

    /// The deepest chain of calls of the program. Nothing has called it, so it has no return address.
    pub fn program(&mut self) -> Result<Vec<Link>, Unknown> {
        let program = self.walk(self.program, Kind::Program)?;
        self.has_place = program.has_place;
        self.check_restart(&program)?;
        Ok(self.chain(&program.peak, 0))
    }

    /// The deepest chain of calls of the function at `entry`, with its return address. Call [`Search::program`] first.
    pub fn function(&mut self, entry: u16) -> Result<Vec<Link>, Unknown> {
        let function = self.summary(entry)?;
        self.check_restart(&function)?;
        Ok(self.chain(&function.peak, -RETURN_ADDRESS))
    }

    /// The deepest chain of calls of the task that begins with the function at `entry`. Nothing has called that
    /// function, so it has no return address and cannot return. Call [`Search::program`] first.
    pub fn task(&mut self, entry: u16) -> Result<Vec<Link>, Unknown> {
        let task = self.walk(entry, Kind::Task)?;
        self.check_restart(&task)?;
        Ok(self.chain(&task.peak, 0))
    }

    /// Those of `Records::interrupts` that the function at `entry` gets to. Call [`Search::function`] with it first.
    pub fn interrupts(&self, entry: u16) -> BTreeSet<u16> {
        match self.functions.get(&entry) {
            Some(Ok(function)) => function.interrupts.clone(),
            _ => BTreeSet::new(),
        }
    }

    /// Where the function at `entry` ends the handler for the processor and goes on. Call [`Search::function`] with it
    /// first.
    pub fn lets_in(&self, entry: u16) -> Option<u16> {
        self.functions.get(&entry)?.as_ref().ok()?.lets_in
    }

    /// A jump to the start of the program ends everything before it, unless the stack goes on where it is.
    fn check_restart(&self, function: &Function) -> Result<(), Unknown> {
        match function.restart {
            Some(at) if !self.has_place => {
                Err(Unknown { why: Why::Recursion, at, path: vec![self.program, at, self.program] })
            }
            _ => Ok(()),
        }
    }

    fn chain(&self, peak: &Peak, bottom: i16) -> Vec<Link> {
        let mut heights = Vec::new();
        self.heights(peak, 0, &mut heights);
        // A function can take its arguments and even its return address off the stack before it calls another. Then
        // they do not count any more for those before it.
        for i in (1..heights.len()).rev() {
            heights[i - 1].1 = heights[i - 1].1.min(heights[i].1);
        }
        let mut below = bottom;
        let link = |(at, height): (u16, i16)| {
            let bytes = (height - below).max(0) as u16;
            below = below.max(height);
            Link { at, bytes }
        };
        heights.into_iter().map(link).collect()
    }

    /// SP at the places where each function of the chain to `peak` calls the next one, and at the peak.
    fn heights(&self, peak: &Peak, base: i16, heights: &mut Vec<(u16, i16)>) {
        heights.extend(peak.calls.iter().map(|call| (call.at, base + call.sp)));
        match peak.callee {
            None => heights.push((peak.at, base + peak.height)),
            Some((function, sp)) => {
                heights.push((peak.at, base + sp));
                if let Some(Ok(function)) = self.functions.get(&function) {
                    self.heights(&function.peak, base + sp + RETURN_ADDRESS, heights);
                }
            }
        }
    }

    fn summary(&mut self, entry: u16) -> Result<Rc<Function>, Unknown> {
        if let Some(known) = self.functions.get(&entry) {
            return known.clone();
        }
        let result = self.walk(entry, Kind::Function).map(Rc::new);
        self.functions.insert(entry, result.clone());
        result
    }

    /// Follows the code from `entry` with what is known of the functions it calls. If that does not tell where the stack
    /// pointer goes, follows it once more, through these functions as well.
    fn walk(&mut self, entry: u16, kind: Kind) -> Result<Function, Unknown> {
        self.open.push(entry);
        let result = Walk::new(entry, self.program, kind, false).run(self).or_else(|unknown| match unknown.why {
            why if why.depends_on_caller() => Walk::new(entry, self.program, kind, true).run(self).map_err(|_| unknown),
            _ => Err(unknown),
        });
        self.open.pop();
        result
    }
}

/// The functions on the way to where a walk is.
fn path(search: &Search, calls: &[Call]) -> Vec<u16> {
    search.open.iter().copied().chain(calls.iter().map(|call| call.function)).collect()
}

/// A search through all states that a function, or the program, can be in.
struct Walk {
    entry: u16,
    /// The start of the program.
    program: u16,
    kind: Kind,
    /// Follow every call with the values of the caller.
    is_detailed: bool,
    waiting: Vec<(State, Vec<Call>)>,
    /// By program counter, stack pointer, `State::start` and calls.
    seen: HashMap<(u16, i16, Option<u8>, Vec<Call>), State>,
    peak: Peak,
    ends: Vec<State>,
    start: Option<u8>,
    interrupts: BTreeSet<u16>,
    restart: Option<u16>,
    ends_in_reti: bool,
    lets_in: Option<u16>,
}

impl Walk {
    fn new(entry: u16, program: u16, kind: Kind, is_detailed: bool) -> Walk {
        Walk {
            entry,
            program,
            kind,
            is_detailed,
            waiting: vec![(State::new(entry), Vec::new())],
            seen: HashMap::new(),
            peak: Peak { at: entry, ..Peak::default() },
            ends: Vec::new(),
            start: None,
            interrupts: BTreeSet::new(),
            restart: None,
            ends_in_reti: false,
            lets_in: None,
        }
    }

    fn run(mut self, search: &mut Search) -> Result<Function, Unknown> {
        let mut patience = PATIENCE;
        while let Some((mut state, calls)) = self.waiting.pop() {
            loop {
                let (at, mut height) = (state.pc, state.sp);
                search.note_priority(at);
                let unknown = |why| Unknown { why, at, path: path(search, &calls) };
                patience = patience.checked_sub(1).ok_or_else(|| unknown(Why::Patience))?;
                if search.records.interrupts.iter().any(|(_, function)| *function == at) {
                    self.interrupts.insert(at);
                }
                if let Some(bytes) = search.records.switches.get(&at) {
                    self.reach(state.sp - RETURN_ADDRESS + i16::from(*bytes), at, &calls, None);
                    let (high, low) = (state.pop(), state.pop());
                    state.resume();
                    self.back(at, state, calls.clone(), high, low, false).map_err(unknown)?;
                    break;
                }

                let base = calls.last().map_or(0, |call| call.sp + RETURN_ADDRESS);
                let caller = Caller { base, is_program: self.kind == Kind::Program && calls.is_empty() };
                let next = state.step(&search.machine, &caller).map_err(unknown)?;
                if !(-0x100..0x100).contains(&(state.sp - base)) {
                    return Err(unknown(Why::Growth));
                }
                if state.start != self.start {
                    // The program counts from the place that it chooses for its stack. It can choose only one, and use
                    // none before.
                    if self.start.is_none() && self.peak.height == 0 {
                        (self.start, self.peak) = (state.start, Peak { at, ..Peak::default() });
                        height = state.sp;
                    } else if state.start.is_some() || height.max(state.sp) > 0 {
                        return Err(unknown(Why::StackPointer));
                    }
                }

                let targets = match &next {
                    Next::Call(target) => vec![*target],
                    Next::Pointer => match search.records.pointers.get(&at) {
                        None => return Err(unknown(Why::Jump)),
                        Some(targets) if targets.is_empty() => return Err(unknown(Why::NoFunction)),
                        Some(targets) => targets.iter().copied().collect(),
                    },
                    _ => {
                        if state.start == self.start {
                            self.reach(height.max(state.sp), at, &calls, None);
                        }
                        match next {
                            Next::On => continue,
                            Next::To(targets) => {
                                for pc in targets {
                                    self.go(at, state.moved_to(pc), calls.clone());
                                }
                            }
                            Next::Back(high, low) => {
                                let is_reti = search.machine.byte(at) == Ok(RETI);
                                self.back(at, state, calls.clone(), high, low, is_reti).map_err(unknown)?;
                            }
                            Next::Call(_) | Next::Pointer => unreachable!(),
                        }
                        break;
                    }
                };
                for target in targets {
                    self.enter(search, target, at, &state, &calls)?;
                }
                break;
            }
        }
        Ok(Function {
            peak: self.peak,
            ends: self.ends,
            interrupts: self.interrupts,
            has_place: self.start.is_some(),
            restart: self.restart,
            ends_in_reti: self.ends_in_reti,
            lets_in: self.lets_in,
        })
    }

    /// Goes through a function whose return address is on top of the stack.
    fn enter(
        &mut self,
        search: &mut Search,
        function: u16,
        at: u16,
        state: &State,
        calls: &[Call],
    ) -> Result<(), Unknown> {
        let sp = state.sp - RETURN_ADDRESS;
        if function == self.program {
            self.reach(state.sp, at, calls, None);
            self.restart = Some(at);
            return Ok(());
        }
        let mut path = path(search, calls);
        if let Some(first) = path.iter().position(|open| *open == function) {
            path.push(function);
            return Err(Unknown { why: Why::Recursion, at, path: path.split_off(first) });
        }

        if !self.is_detailed && calls.is_empty() {
            match search.summary(function) {
                Ok(known) => {
                    self.restart = self.restart.or(known.restart);
                    self.interrupts.extend(&known.interrupts);
                    self.lets_in = self.lets_in.or(known.lets_in).or(known.ends_in_reti.then_some(at));
                    self.reach(state.sp + known.peak.height, at, calls, Some((function, sp)));
                    let (high, low) = (state.stacked(state.sp), state.stacked(state.sp - 1));
                    for end in &known.ends {
                        let back = self.back(at, state.after(end), Vec::new(), high, low, false);
                        back.map_err(|why| Unknown { why, at, path: path.clone() })?;
                    }
                    return Ok(());
                }
                Err(unknown) if !unknown.why.depends_on_caller() => return Err(unknown),
                Err(_) => {}
            }
        }
        let mut calls = calls.to_vec();
        calls.push(Call { function, at, sp, back: state.pc });
        self.reach(state.sp, function, &calls, None);
        self.go(at, state.moved_to(function), calls);
        Ok(())
    }

    fn go(&mut self, at: u16, state: State, calls: Vec<Call>) {
        if state.pc == self.program {
            self.restart = Some(at);
            return;
        }
        match self.seen.entry((state.pc, state.sp, state.start, calls)) {
            Entry::Vacant(place) => {
                self.waiting.push((state.clone(), place.key().3.clone()));
                place.insert(state);
            }
            Entry::Occupied(mut place) => {
                if place.get_mut().join(&state) {
                    self.waiting.push((place.get().clone(), place.key().3.clone()));
                }
            }
        }
    }

    /// Goes to a return address: that of a call within the walk, or that of the function itself.
    fn back(
        &mut self,
        at: u16,
        mut state: State,
        mut calls: Vec<Call>,
        high: Byte,
        low: Byte,
        is_reti: bool,
    ) -> Result<(), Why> {
        match (high, low) {
            (Stacked(0), Stacked(-1)) if self.kind != Kind::Task => {
                self.ends_in_reti |= is_reti;
                match self.ends.iter_mut().find(|end| end.sp == state.sp) {
                    Some(end) => _ = end.join(&state),
                    None => self.ends.push(state),
                }
            }
            _ => {
                let (Some(high), Some(low)) = (high.value(), low.value()) else { return Err(Why::Return) };
                self.lets_in = self.lets_in.or(is_reti.then_some(at));
                state.pc = u16::from_be_bytes([high, low]);
                if let Some(returned) = calls.iter().rposition(|call| call.back == state.pc) {
                    calls.truncate(returned);
                }
                self.go(at, state, calls);
            }
        }
        Ok(())
    }

    fn reach(&mut self, height: i16, at: u16, calls: &[Call], callee: Option<(u16, i16)>) {
        // Of two ways to the same height, the one through more functions says more. The first instruction says the least: it
        // may only be a jump to the function.
        let peak = &self.peak;
        let says_more = callee.is_some() && peak.callee.is_none() || height == 0 && peak.at == self.entry;
        if height > peak.height || height == peak.height && says_more {
            self.peak = Peak { height, at, calls: calls.to_vec(), callee };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elf::Chunk;
    use crate::profile::Span;

    /// CODE from address 0, in hexadecimal. What follows a semicolon is a comment.
    fn code(text: &str) -> Vec<Chunk> {
        let digits = text.lines().flat_map(|line| line.split(';').next()).flat_map(str::split_whitespace);
        vec![Chunk { address: 0, bytes: digits.map(|byte| u8::from_str_radix(byte, 16).unwrap()).collect() }]
    }

    fn machine(code: &[Chunk]) -> Machine<'_> {
        Machine { code, registers: Span::new(0x30, 0x48), priority_registers: &[0xb8] }
    }

    fn search<T>(text: &str, find: impl FnOnce(&mut Search) -> T) -> T {
        search_from(0xffff, text, find)
    }

    /// The program starts at `entry`.
    fn search_from<T>(entry: u16, text: &str, find: impl FnOnce(&mut Search) -> T) -> T {
        search_with(&Records::default(), entry, text, find)
    }

    fn search_with<T>(records: &Records, entry: u16, text: &str, find: impl FnOnce(&mut Search) -> T) -> T {
        find(&mut Search::new(machine(&code(text)), entry, records))
    }

    /// The depth of the function at 0, without its return address.
    fn depth(text: &str) -> u16 {
        search(text, |s| s.function(0)).unwrap().iter().map(|link| link.bytes).sum::<u16>() - 2
    }

    fn unknown(text: &str) -> (Why, u16) {
        let unknown = search(text, |s| s.function(0)).unwrap_err();
        (unknown.why, unknown.at)
    }

    fn links(chain: &[Link]) -> Vec<(u16, u16)> {
        chain.iter().map(|link| (link.at, link.bytes)).collect()
    }

    #[test]
    fn the_deepest_branch_counts() {
        assert_eq!(depth("22"), 0);
        let branches = "
            60 09           ; 00: jz 0b
            c0 e0 c0 f0     ; 02: push acc; push b
            d0 f0 d0 e0     ; 06: pop b; pop acc
            22              ; 0a: ret
            c0 e0 d0 e0 22  ; 0b: push acc; pop acc; ret";
        assert_eq!(depth(branches), 2);
    }

    #[test]
    fn a_jump_can_enter_in_the_middle_of_an_instruction() {
        // 00: jz 03; 02: mov dptr, #c0e0 or, from 03, push acc; 05: pop acc; ret
        assert_eq!(unknown("60 01 90 c0 e0 d0 e0 22"), (Why::Return, 0x07));
        // 00: jz 03; 02: mov a, #c0; mov psw, #e0 or, from 03, push 75; pop acc; 07: ret
        assert_eq!(depth("60 01 74 c0 75 d0 e0 22"), 1);
    }

    #[test]
    fn a_call_adds_its_return_address_and_the_depth_of_the_function() {
        let calls = "
            c0 07           ; 00: push 7
            12 00 08        ; 02: lcall 8
            d0 07 22        ; 05: pop 7; ret
            c0 00 c0 01     ; 08: push 0; push 1
            d0 01 d0 00 22  ; 0c: pop 1; pop 0; ret";
        assert_eq!(depth(calls), 1 + 2 + 2);
        let chain = search(calls, |s| s.function(0)).unwrap();
        assert_eq!(links(&chain), [(0x02, 3), (0x0a, 4)]);
    }

    #[test]
    fn short_calls_and_jumps_stay_in_their_page() {
        let mut image = code("22");
        // 07fe: acall 0900, from the page of the next instruction; 0800: ret; 0801: push 0; pop 0; ret; 0900: ajmp 0801
        image[0].bytes.resize(0x07fe, 0);
        image[0].bytes.extend([0x31, 0x00, 0x22]);
        image[0].bytes.extend([0xc0, 0x00, 0xd0, 0x00, 0x22]);
        image[0].bytes.resize(0x0900, 0);
        image[0].bytes.extend([0x01, 0x01]);
        let records = Records::default();
        assert_eq!(
            links(&Search::new(machine(&image), 0xffff, &records).function(0x07fe).unwrap()),
            [(0x07fe, 2), (0x0801, 3)]
        );
    }
    #[test]
    fn a_frame_is_allocated_and_released_by_adding_to_sp() {
        let frame = "
            c0 07               ; 00: push 7
            e5 81 24 4c f5 81   ; 02: mov a, sp; add a, #4c; mov sp, a
            12 00 14            ; 08: lcall 14
            e5 81 24 b4 f5 81   ; 0b: mov a, sp; add a, #b4; mov sp, a
            d0 07 22            ; 11: pop 7; ret
            15 81 05 81 05 81 15 81 22 ; 14: dec sp; inc sp; inc sp; dec sp; ret";
        assert_eq!(depth(frame), 1 + 0x4c + 2 + 1);
    }

    #[test]
    fn a_frame_of_more_than_half_of_the_memory_is_not_taken_for_a_release() {
        // The function cannot be clear on its own, because the size of its frame is in r2.
        let frames = "
            e5 81 24 7c f5 81   ; 00: mov a, sp; add a, #124; mov sp, a
            7a 90               ; 06: mov r2, #144
            12 00 12            ; 08: lcall 12
            e5 81 24 84 f5 81   ; 0b: mov a, sp; add a, #-124; mov sp, a
            22                  ; 11: ret
            e5 81 2a f5 81      ; 12: mov a, sp; add a, r2; mov sp, a
            e5 81 24 70 f5 81   ; 17: mov a, sp; add a, #-144; mov sp, a
            22                  ; 1d: ret";
        assert_eq!(depth(frames), 124 + 2 + 144);
    }

    #[test]
    fn a_loop_that_pushes_ends_or_is_an_error() {
        // 00: push acc; sjmp 00
        assert_eq!(unknown("c0 e0 80 fc"), (Why::Growth, 0x00));
        // 00: mov r2, #5; 02: push acc; djnz r2, 02; 06: mov r2, #5; 08: pop acc; djnz r2, 08; ret
        assert_eq!(depth("7a 05 c0 e0 da fc 7a 05 d0 e0 da fc 22"), 5);
        // The same, but with a count that nobody knows.
        assert_eq!(unknown("c0 e0 da fc 22").0, Why::Growth);
        // 00: mov r2, #5; lcall 06; ret; 06: push acc; djnz r2, 06; ...: the caller knows the count.
        let counted = "
            7a 05 12 00 06 22   ; 00: mov r2, #5; lcall 06; ret
            8a 03               ; 06: mov 3, r2
            c0 e0 da fc         ; 08: push acc; djnz r2, 08
            d0 e0 db fc 22      ; 0c: pop acc; djnz r3, 0c; ret";
        assert_eq!(depth(counted), 2 + 5);
    }

    #[test]
    fn a_return_to_a_pushed_address_is_a_jump() {
        // 00: mov a, #0a; push acc; clr a; push acc; ret; 08: nop; nop; 0a: push acc; pop acc; ret
        assert_eq!(depth("74 0a c0 e0 e4 c0 e0 22 00 00 c0 e0 d0 e0 22"), 2);
        // 00: push acc; push acc; ret: to where?
        assert_eq!(unknown("c0 e0 c0 e0 22"), (Why::Return, 0x04));
        // 00: push acc; ret
        assert_eq!(unknown("c0 e0 22"), (Why::Return, 0x02));
    }

    #[test]
    fn a_jump_to_a_function_takes_no_return_address() {
        let tail = "
            12 00 04 22         ; 00: lcall 04; ret
            c0 e0 d0 e0         ; 04: push acc; pop acc
            02 00 0b            ; 08: ljmp 0b
            c0 e0 c0 e0         ; 0b: push acc; push acc
            d0 e0 d0 e0 22      ; 0f: pop acc; pop acc; ret";
        assert_eq!(depth(tail), 2 + 2);
        // Two functions that jump to each other are a loop, not a recursion.
        assert_eq!(depth("60 03 02 00 06 22 02 00 00"), 0);
    }

    #[test]
    fn the_deepest_place_is_in_the_function_and_not_in_a_jump_to_it() {
        // 00: ljmp 04; 04: reti
        assert_eq!(links(&search("02 00 04 00 32", |s| s.function(0)).unwrap()), [(0x04, 2)]);
    }

    #[test]
    fn the_stack_pointer_can_be_on_the_stack() {
        // 00: push sp; dec sp; ret
        assert_eq!(depth("c0 81 15 81 22"), 1);
        // 00: push sp; pop sp: this is one more than before.
        assert_eq!(unknown("c0 81 d0 81 22"), (Why::Return, 0x04));
        // 00: mov r2, sp; push acc; push acc; mov sp, r2; ret
        assert_eq!(depth("aa 81 c0 e0 c0 e0 8a 81 22"), 2);
    }

    #[test]
    fn a_new_psw_has_a_new_carry() {
        // 00: setb c; mov psw, #0; jc 0a; push acc; pop acc; 0a: ret
        assert_eq!(depth("d3 75 d0 00 40 04 c0 e0 d0 e0 22"), 1);
        // 00: push psw; setb c; pop psw; jc 0b; push acc; push acc; pop acc; pop acc; ret
        assert_eq!(depth("c0 d0 d3 d0 d0 40 08 c0 e0 c0 e0 d0 e0 d0 e0 22"), 2);
    }

    #[test]
    fn a_function_can_fall_through_to_the_next_one() {
        // 00: lcall 04; ret; 04: push acc; pop acc; 08: push acc; push b; pop b; pop acc; ret
        assert_eq!(depth("12 00 04 22 c0 e0 d0 e0 c0 e0 c0 f0 d0 f0 d0 e0 22"), 2 + 2);
    }

    #[test]
    fn a_function_can_take_its_return_address_and_arguments_off_the_stack() {
        let callee_pops = "
            c0 e0 c0 e0         ; 00: push acc; push acc
            12 00 0a            ; 04: lcall 0a
            c0 e0 22            ; 07: push acc; ret     <- wrong unless the function took both arguments
            d0 83 d0 82         ; 0a: pop dph; pop dpl
            d0 e0 d0 e0         ; 0e: pop acc; pop acc
            e4 73               ; 12: clr a; jmp @a+dptr";
        assert_eq!(unknown(callee_pops), (Why::Return, 0x09));
        assert_eq!(depth(&callee_pops.replace("c0 e0 22 ", "00 00 22 ")), 2 + 2);
    }

    #[test]
    fn a_function_can_return_with_a_jump_and_be_called_again() {
        // The caller has to be followed with its values, because the function reads the size of its frame from r2.
        let returns_twice = "
            7a 03               ; 00: mov r2, #3
            12 00 09            ; 02: lcall 09
            12 00 09            ; 05: lcall 09
            22                  ; 08: ret
            d0 83 d0 82         ; 09: pop dph; pop dpl
            e5 81 2a f5 81      ; 0d: mov a, sp; add a, r2; mov sp, a
            c3 9a f5 81         ; 12: clr c; subb a, r2; mov sp, a
            e4 73               ; 16: clr a; jmp @a+dptr";
        assert_eq!(depth(returns_twice), 3);
    }

    #[test]
    fn a_pointer_that_walks_over_the_stack_changes_no_register() {
        // The count in r2 has to be known after the loop, or the last one could pop anything.
        let clears_a_frame = "
            7a 03 7b 03         ; 00: mov r2, #3; mov r3, #3
            c0 e0 da fc         ; 04: push acc; djnz r2, 04
            a8 81               ; 08: mov r0, sp
            7a 03               ; 0a: mov r2, #3
            76 00 18 da fb      ; 0c: mov @r0, #0; dec r0; djnz r2, 0c
            d0 e0 db fc 22      ; 11: pop acc; djnz r3, 11; ret";
        assert_eq!(depth(clears_a_frame), 3);
    }

    #[test]
    fn a_pointer_that_walks_over_the_stack_changes_no_return_address() {
        // The function has to be followed with the values of its caller, because the size of its frame is in r2.
        let clears_for_its_caller = "
            7a 03               ; 00: mov r2, #3
            c0 e0 c0 e0 c0 e0   ; 02: push acc; push acc; push acc
            a8 81               ; 08: mov r0, sp
            12 00 14            ; 0a: lcall 14
            d0 e0 d0 e0 d0 e0 22 ; 0d: pop acc; pop acc; pop acc; ret
            8a 03               ; 14: mov 3, r2
            76 00 18 db fb      ; 16: mov @r0, #0; dec r0; djnz r3, 16
            e5 81 2a f5 81      ; 1b: mov a, sp; add a, r2; mov sp, a
            c3 9a f5 81 22      ; 20: clr c; subb a, r2; mov sp, a; ret";
        assert_eq!(depth(clears_for_its_caller), 3 + 2 + 3);
    }

    #[test]
    fn a_table_of_jumps_leads_to_all_its_entries() {
        let table = "
            90 00 06 23 73 00       ; 00: mov dptr, #06; rl a; jmp @a+dptr
            80 03 80 06 22          ; 06: sjmp 0b; sjmp 10; ret
            c0 e0 d0 e0 22          ; 0b: push acc; pop acc; ret
            c0 e0 c0 e0 d0 e0 d0 e0 22";
        assert_eq!(depth(table), 2);
        assert_eq!(unknown("73"), (Why::Jump, 0x00));
    }

    #[test]
    fn a_call_through_a_pointer_can_reach_each_of_its_targets() {
        let code = code(
            "12 00 04 22            ; 00: lcall 04; ret
             e4 73                  ; 04: clr a; jmp @a+dptr
             22                     ; 06: ret
             c0 e0 d0 e0 22         ; 07: push acc; pop acc; ret",
        );
        let depth = |targets: &[u16]| {
            let pointers = Pointers::from([(0x05, targets.iter().copied().collect())]);
            Search::new(machine(&code), 0xffff, &Records { pointers, ..Records::default() })
                .function(0)
                .map(|chain| chain.iter().map(|link| link.bytes).sum::<u16>())
        };
        assert_eq!(depth(&[0x06]), Ok(2 + 2));
        assert_eq!(depth(&[0x06, 0x07]), Ok(2 + 2 + 1));
        assert_eq!(depth(&[]).map_err(|unknown| unknown.why), Err(Why::NoFunction));
        let recursion = depth(&[0x06, 0x00]).unwrap_err();
        assert_eq!((recursion.why, recursion.path), (Why::Recursion, vec![0x00, 0x04, 0x00]));
    }

    #[test]
    fn a_recursion_names_its_functions() {
        // 00: lcall 04; ret; 04: lcall 08; ret; 08: lcall 04; ret
        let recursion = search("12 00 04 22 12 00 08 22 12 00 04 22", |s| s.function(0)).unwrap_err();
        assert_eq!(recursion, Unknown { why: Why::Recursion, at: 0x08, path: vec![0x04, 0x08, 0x04] });
    }

    #[test]
    fn only_the_program_can_choose_the_place_of_its_stack() {
        let program = "
            75 81 2f                ; 00: mov sp, #2f
            12 00 08                ; 03: lcall 08
            80 fe                   ; 06: sjmp 06
            c0 e0 d0 e0 22          ; 08: push acc; pop acc; ret";
        let chain = search_from(0, program, |s| s.program()).unwrap();
        assert_eq!(links(&chain), [(0x03, 0), (0x08, 3)]);
        assert_eq!(unknown(program), (Why::StackPointer, 0x00));
        // 00: mov sp, 30
        assert_eq!(search_from(0, "85 30 81 80 fe", |s| s.program()).unwrap_err().why, Why::StackPointer);
    }

    #[test]
    fn a_handler_can_change_a_variable_at_any_time() {
        // The program waits for a handler that writes to the variable.
        let waits = "
            75 50 00            ; 00: mov 50, #0
            e5 50 60 fc         ; 03: mov a, 50; jz 03
            c0 e0 d0 e0 22      ; 07: push acc; pop acc; ret";
        assert_eq!(depth(waits), 1);
        // The same between the registers of bank 0 and the variables for bits.
        assert_eq!(depth(&waits.replace("50 ", "08 ")), 1);
        let waits_at_a_pointer = "
            78 50 76 00         ; 00: mov r0, #50; mov @r0, #0
            e6 60 fd            ; 04: mov a, @r0; jz 04
            c0 e0 d0 e0 22      ; 07: push acc; pop acc; ret";
        assert_eq!(depth(waits_at_a_pointer), 1);
        let waits_for_a_local = "
            c0 e0 a8 81 76 00   ; 00: push acc; mov r0, sp; mov @r0, #0
            e6 60 fd            ; 06: mov a, @r0; jz 06
            c0 e0 d0 e0 d0 e0 22 ; 09: push acc; pop acc; pop acc; ret";
        assert_eq!(depth(waits_for_a_local), 2);
    }

    #[test]
    fn a_program_can_start_again() {
        // 00: ljmp 04; 04: mov sp, #2f; lcall 0c; sjmp 0a; 0c: push acc; ljmp 00
        let restarts = "02 00 04 00 75 81 2f 12 00 0c 80 fe c0 e0 02 00 00";
        assert_eq!(links(&search_from(4, restarts, |s| s.program()).unwrap()), [(0x07, 0), (0x0c, 3)]);
        // Without a new stack pointer the stack grows each time.
        let grows = restarts.replace("75 81 2f", "00 00 00");
        assert_eq!(search_from(4, &grows, |s| s.program()).unwrap_err().why, Why::Recursion);
    }

    #[test]
    fn the_program_uses_no_stack_before_it_chooses_the_place() {
        // 00: lcall 08; mov sp, #2f; sjmp 06; 08: ret
        assert_eq!(search_from(0, "12 00 08 75 81 2f 80 fe 22", |s| s.program()).unwrap_err().why, Why::StackPointer);
        // 00: jz 05; mov sp, #2f; 05: push acc; sjmp 07
        assert_eq!(search_from(0, "60 03 75 81 2f c0 e0 80 fe", |s| s.program()).unwrap_err().why, Why::StackPointer);
    }

    #[test]
    fn code_that_is_not_in_the_image_is_an_error() {
        assert_eq!(unknown("12 12 34 22"), (Why::NoProgram, 0x1234));
        assert_eq!(unknown("00"), (Why::NoProgram, 0x01));
        assert_eq!(unknown("a5"), (Why::NoInstruction, 0x00));
    }

    fn switches(records: impl IntoIterator<Item = (u16, u8)>) -> Records {
        Records { switches: records.into_iter().collect(), ..Records::default() }
    }

    #[test]
    fn a_task_has_no_return_address() {
        let task = "
            12 00 05            ; 00: lcall 05
            80 fb               ; 03: sjmp 00
            c0 e0 d0 e0 22      ; 05: push acc; pop acc; ret";
        let chain = search(task, |s| s.task(0)).unwrap();
        assert_eq!(links(&chain), [(0x00, 0), (0x05, 3)]);
        // 00: push acc; pop acc; ret
        let unknown = search("c0 e0 d0 e0 22", |s| s.task(0)).unwrap_err();
        assert_eq!((unknown.why, unknown.at), (Why::Return, 0x04));
        // 00: mov sp, #2f; sjmp 03
        assert_eq!(search("75 81 2f 80 fe", |s| s.task(0)).unwrap_err().why, Why::StackPointer);
    }

    #[test]
    fn a_switch_counts_its_bytes_and_comes_back() {
        let yields = "
            c0 e0               ; 00: push acc
            12 00 08            ; 02: lcall 08
            d0 e0 22            ; 05: pop acc; ret
            c5 30 c5 81 c5 30 22 ; 08: xch a, 30; xch a, sp; xch a, 30; ret";
        assert_eq!(unknown(yields).0, Why::StackPointer);
        for (bytes, links_of_switch) in [(2, 2), (7, 7)] {
            let chain = search_with(&switches([(0x08, bytes)]), 0xffff, yields, |s| s.function(0)).unwrap();
            assert_eq!(links(&chain), [(0x02, 3), (0x08, links_of_switch)]);
        }
    }

    #[test]
    fn a_jump_to_a_switch_uses_the_return_address_of_the_function() {
        let jumps = "
            12 00 07            ; 00: lcall 07
            c0 e0 80 fc         ; 03: push acc; sjmp 03
            02 00 0a            ; 07: ljmp 0a
            f5 81 22            ; 0a: mov sp, a; ret";
        let search = |text: &str| search_with(&switches([(0x0a, 4)]), 0xffff, text, |s| s.function(0));
        assert_eq!(search(jumps).unwrap_err().why, Why::Growth);
        let chain = search(&jumps.replace("c0 e0 80 fc ", "00 00 00 22 ")).unwrap();
        assert_eq!(links(&chain), [(0x00, 2), (0x0a, 4)]);
    }

    #[test]
    fn other_tasks_change_the_registers_during_a_switch() {
        // The count in r2 is known before the switch only.
        let counted = "
            7a 02               ; 00: mov r2, #2
            12 00 0c            ; 02: lcall 0c
            c0 e0 da fc         ; 05: push acc; djnz r2, 05
            22 00 00            ; 09: ret
            22                  ; 0c: ret";
        let why = |records| search_with(&records, 0xffff, counted, |s| s.function(0)).unwrap_err().why;
        assert_eq!(why(switches([])), Why::Return);
        assert_eq!(why(switches([(0x0c, 2)])), Why::Growth);
        // So the stack pointer has to be on the stack, not in r2.
        let in_register = "
            aa 81 c0 e0         ; 00: mov r2, sp; push acc
            12 00 0c            ; 04: lcall 0c
            8a 81 22 00 00      ; 07: mov sp, r2; ret
            22                  ; 0c: ret";
        let depth = |text| {
            let chain = search_with(&switches([(0x0c, 2)]), 0xffff, text, |s| s.function(0));
            chain.map(|chain| links(&chain)).map_err(|unknown| unknown.why)
        };
        assert_eq!(depth(in_register), Err(Why::StackPointer));
        let on_stack = "
            c0 81 c0 e0         ; 00: push sp; push acc
            12 00 0c            ; 04: lcall 0c
            d0 e0 d0 81 22      ; 07: pop acc; pop sp; ret  <- SP is 1 more than before
            22                  ; 0c: ret";
        assert_eq!(depth(on_stack), Err(Why::Return));
        assert_eq!(depth(&on_stack.replace("d0 81 22", "15 81 22")), Ok(vec![(0x04, 4), (0x0c, 2)]));
    }

    #[test]
    fn the_functions_for_interrupts_that_a_handler_gets_to() {
        let handlers = "
            12 00 0c 32         ; 00: lcall 0c; reti
            02 00 0d            ; 04: ljmp 0d
            32                  ; 07: reti
            00 00 00 00         ; 08
            22                  ; 0c: ret
            22                  ; 0d: ret";
        let interrupts = BTreeSet::from([("a".into(), 0x0c), ("b".into(), 0x0d)]);
        let records = Records { interrupts, ..Records::default() };
        search_with(&records, 0xffff, handlers, |search| {
            for (entry, expected) in [(0x00, &[0x0c][..]), (0x04, &[0x0d]), (0x07, &[]), (0x0d, &[0x0d])] {
                search.function(entry).unwrap();
                assert_eq!(search.interrupts(entry), expected.iter().copied().collect(), "{entry:#x}");
            }
        });
    }
}
