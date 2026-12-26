//! Finds values in the bytes that several objects share that one object still needs when another one overwrites them.
//! A compiler puts only functions there that call no others, but assembly is free to do anything.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::conflicts::Context;
use super::search::Search;
use super::trace::{Access, Callee, Frame, Id, Touch};
use crate::sdcc::{Layout, Shared};

/// Why the objects cannot share the bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loss {
    /// `writer` can overwrite what the function with `reader` still needs. Both are instructions, and `objects` those whose
    /// variables they use, as indices of [`Shared::objects`].
    Overwritten { reader: u16, writer: u16, objects: [usize; 2] },
    /// Nothing says whose variable this instruction uses.
    Unclear(u16),
}

/// The first loss, if there is one. The first one of the `contexts` is the program. The traces must have all their calls.
pub fn loss(search: &Search, layout: &Layout, contexts: &[Context]) -> Option<Loss> {
    let shared = layout.shared.as_ref()?;
    let mut frames = Vec::new();
    let mut seen = BTreeSet::new();
    contexts.iter().for_each(|context| collect(search, (context.entry, 0), &mut seen, &mut frames));

    let steps = frames.iter().flat_map(|(_, frame)| &frame.steps);
    let touches = steps.flat_map(|(at, step)| step.touches.iter().map(|touch| (*at, *touch))).collect::<Vec<_>>();
    // Only code from elsewhere uses a number as an address there: for the parameters that it passes.
    let is_unclear = |(at, touch): &&(u16, Touch)| {
        touch.owner.is_none() && (touch.access != Access::Write || layout.code(*at).is_some())
    };
    if let Some((at, _)) = touches.iter().find(is_unclear) {
        return Some(Loss::Unclear(*at));
    }

    (shared.place.start as u16..shared.place.end as u16).find_map(|byte| {
        let writes = touches.iter().filter(|(_, touch)| writes(touch, byte, shared));
        let mut flow = Flow {
            search,
            shared,
            byte,
            written: writes.map(|(at, touch)| Write { at: *at, object: touch.owner }).collect(),
            effects: HashMap::new(),
            passed: BTreeMap::new(),
            loss: None,
        };
        for (id, frame) in &frames {
            let effect = flow.effect(*id, frame);
            flow.effects.insert(*id, effect);
        }
        // What a handler or a task finds when it begins can come from everyone.
        let others = contexts.iter().skip(1).filter_map(|context| flow.effects.get(&(context.entry, 0)));
        let reads = others.flat_map(|effect| effect.reads.iter().copied()).collect::<Vec<_>>();
        let values = flow.written.iter().map(|write| Value::Written(*write)).collect();
        reads.into_iter().for_each(|read| flow.read(read, &values, &mut Effect::default()));
        flow.loss
    })
}

/// Adds the frames that run from `id` on, each behind those that it calls. No function calls itself: its need for stack
/// would not be known.
fn collect<'a>(search: &'a Search, id: Id, seen: &mut BTreeSet<Id>, frames: &mut Vec<(Id, &'a Frame)>) {
    let Some(frame) = search.traces.get(&id.0).and_then(|trace| trace.frames.get(id.1)) else { return };
    if seen.insert(id) {
        frame.calls.iter().for_each(|(_, callee)| collect(search, callee.id(id), seen, frames));
        frames.push((id, frame));
    }
}

/// Whether the byte can get another value. A pointer to a variable can do it for all behind it.
fn writes(touch: &Touch, byte: u16, shared: &Shared) -> bool {
    match touch.access {
        Access::Read => false,
        Access::Write | Access::Change => touch.address == byte,
        Access::Address => touch.owner.is_some_and(|owner| shared.objects[owner].reaches(touch.address, byte)),
    }
}

/// An instruction that needs what a variable of this object has.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Read {
    at: u16,
    object: usize,
}

/// An instruction that gives a variable of this object a value. `None` for a parameter that Rust passes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Write {
    at: u16,
    object: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Value {
    /// The one from before the function.
    Before,
    Written(Write),
}

#[derive(Clone, Default, PartialEq)]
struct State {
    /// Those that the byte can have.
    values: BTreeSet<Value>,
    /// Where the function has taken an address to use the byte, nobody knows until when.
    pointers: BTreeSet<Read>,
}

/// What a frame does, whoever calls it.
#[derive(Default)]
struct Effect {
    /// The instructions that can read the value from before.
    reads: BTreeSet<Read>,
    writes: BTreeSet<Write>,
    /// The values that the byte can have at the end.
    ends: BTreeSet<Value>,
}

/// Where the values of one byte go.
struct Flow<'a> {
    search: &'a Search<'a>,
    shared: &'a Shared,
    byte: u16,
    /// All in the program.
    written: BTreeSet<Write>,
    /// Of the frames that are done.
    effects: HashMap<Id, Effect>,
    /// The object with the function that gets what Rust writes, by the instruction.
    passed: BTreeMap<u16, usize>,
    loss: Option<Loss>,
}

impl Flow<'_> {
    fn effect(&mut self, id: Id, frame: &Frame) -> Effect {
        let mut effect = Effect::default();
        let first = State { values: [Value::Before].into(), ..State::default() };
        let mut states = BTreeMap::from([(frame.function, first)]);
        let mut waiting = vec![frame.function];
        while let Some(at) = waiting.pop() {
            let Some(step) = frame.steps.get(&at) else { continue };
            let mut state = states[&at].clone();
            step.touches.iter().for_each(|touch| self.touch(frame.function, at, touch, &mut state, &mut effect));

            let callees = frame.calls.range((at, Callee::Function(0))..).take_while(|(other, _)| *other == at);
            let values = callees.map(|(_, callee)| self.call(callee.id(id), &state, &mut effect)).collect::<Vec<_>>();
            if !values.is_empty() {
                state.values = values.into_iter().flatten().collect();
            }
            if self.search.records.switches.contains_key(&at) {
                // All other tasks can run now.
                let written = self.written.clone();
                written.iter().for_each(|write| self.write(*write, &state, &mut effect));
                state.values.extend(written.into_iter().map(Value::Written));
            }

            if frame.ends.contains(&at) {
                effect.ends.extend(&state.values);
            }
            for next in &step.next {
                let known = states.entry(*next).or_default();
                let mut both = known.clone();
                both.values.extend(&state.values);
                both.pointers.extend(&state.pointers);
                if both != *known || !frame.steps.contains_key(next) {
                    *known = both;
                    waiting.push(*next);
                }
            }
        }
        effect
    }

    fn touch(&mut self, function: u16, at: u16, touch: &Touch, state: &mut State, effect: &mut Effect) {
        let write = Write { at, object: touch.owner };
        let reads = match touch.access {
            Access::Read | Access::Change => touch.address == self.byte,
            Access::Write => false,
            Access::Address => {
                let owner = touch.owner.map(|owner| &self.shared.objects[owner]);
                owner.is_some_and(|o| o.reaches(touch.address, self.byte) && o.is_parameter(at, touch.address))
            }
        };
        if let Some(object) = touch.owner.filter(|_| reads) {
            let mut values = state.values.clone();
            if !self.shared.objects[object].is_passed(function, self.byte) {
                values.remove(&Value::Before);
            }
            self.read(Read { at, object }, &values, effect);
        }
        if writes(touch, self.byte, self.shared) {
            self.write(write, state, effect);
            state.values = [Value::Written(write)].into();
        }
        if let Some(object) =
            touch.owner.filter(|_| touch.access == Access::Address && writes(touch, self.byte, self.shared))
        {
            state.pointers.insert(Read { at, object });
        }
    }

    /// The values behind a call.
    fn call(&mut self, callee: Id, state: &State, effect: &mut Effect) -> BTreeSet<Value> {
        let Some(known) = self.effects.remove(&callee) else { return BTreeSet::new() };
        known.reads.iter().for_each(|read| self.read(*read, &state.values, effect));
        known.writes.iter().for_each(|write| self.write(*write, state, effect));
        let mut values = known.ends.clone();
        if values.remove(&Value::Before) {
            values.extend(&state.values);
        }
        self.effects.insert(callee, known);
        values
    }

    fn read(&mut self, read: Read, values: &BTreeSet<Value>, effect: &mut Effect) {
        for value in values {
            let loss = match *value {
                Value::Before => {
                    effect.reads.insert(read);
                    continue;
                }
                Value::Written(Write { object: Some(object), .. }) if object == read.object => continue,
                Value::Written(Write { at, object: Some(object) }) => {
                    Loss::Overwritten { reader: read.at, writer: at, objects: [read.object, object] }
                }
                // Rust does not know that two functions have their parameters at one place, so it writes for one.
                Value::Written(Write { at, object: None }) => {
                    if *self.passed.entry(at).or_insert(read.object) == read.object {
                        continue;
                    }
                    Loss::Unclear(at)
                }
            };
            self.loss.get_or_insert(loss);
        }
    }

    fn write(&mut self, write: Write, state: &State, effect: &mut Effect) {
        effect.writes.insert(write);
        if let Some(pointer) = state.pointers.iter().find(|pointer| Some(pointer.object) != write.object) {
            self.loss.get_or_insert(match write.object {
                Some(object) => {
                    Loss::Overwritten { reader: pointer.at, writer: write.at, objects: [pointer.object, object] }
                }
                None => Loss::Unclear(write.at),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elf::Chunk;
    use crate::profile::Span;
    use crate::sdcc::{Memory, Part};
    use crate::stack::calls::Records;
    use crate::stack::machine::Machine;

    /// Where the instructions that `code` names are, with what they take from an object: the name of the object and the
    /// place of the operand.
    type Code<'a> = &'a [(u16, &'a str)];

    /// The instruction that reads and the one that writes, twice the same if it is not clear whose variable it uses.
    /// The bytes 50 to 57 belong to the objects a, b and c. A byte of code with such a letter behind it is the address of a
    /// variable of that object. Each object has two functions with names, at its start and 20 behind it. The parameter of
    /// the first one is at 50, that of the second one at 53. The one at 80 comes from an assembler, a from 00 and b from 40
    /// on from a compiler.
    fn find(code: Code) -> Option<(u16, u16)> {
        find_with(&Records::default(), &[], code)
    }

    /// `handlers` are the first instructions of those.
    fn find_with(records: &Records, handlers: &[u16], code: Code) -> Option<(u16, u16)> {
        let mut bytes = vec![0; 0x100];
        let mut owners = Vec::new();
        for (at, text) in code {
            for (at, digits) in (*at..).zip(text.split_whitespace()) {
                bytes[usize::from(at)] = u8::from_str_radix(&digits[..2], 16).unwrap();
                owners.extend(digits.get(2..).filter(|owner| !owner.is_empty()).map(|owner| (at, owner.to_string())));
            }
        }
        let part = |mark: &str, memory, size| Part {
            section: String::new(),
            mark: mark.into(),
            memory,
            size,
            is_overlay: memory == Memory::Data,
            symbols: Vec::new(),
            variables: Vec::new(),
            outside: Vec::new(),
        };
        let mut layout = Layout::new(Some(Span::new(0x50, 0x58)));
        for (object, start, is_c) in [("a", 0x00, true), ("b", 0x40, true), ("c", 0x80, false)] {
            let (own, other) = owners
                .iter()
                .filter(|(at, _)| (start..start + 0x40).contains(at))
                .partition::<Vec<_>, _>(|(_, owner)| owner == object);
            let offset = |at: u16| u32::from(at - start);
            let variable = |at: u16| u32::from(bytes[usize::from(at)] - 0x50);
            let variables = own.iter().map(|(at, _)| (offset(*at), 1, variable(*at))).collect();
            let outside = other.iter().map(|(at, owner)| (offset(*at), format!("_{owner}_PARM_2"))).collect();
            let names = [(0, format!("_{object}_PARM_2")), (3, format!("_{object}_next_PARM_2"))].into();
            let functions = [(0, format!("_{object}")), (0x20, format!("_{object}_next"))].into();
            let parts = [
                Part { symbols: functions, variables, outside, ..part("code", Memory::Code, 0x40) },
                Part { symbols: names, ..part("shared", Memory::Data, 8) },
            ];
            layout.add(object, is_c, &parts, |mark| Some(if mark == "code" { start.into() } else { 0x50 }));
        }
        let image = vec![Chunk { address: 0, bytes }];
        let machine = Machine { code: &image, registers: Span::new(0x30, 0x48), priority_registers: &[] };
        let mut search = Search::new(machine, 0, records);
        search.layout = Some(&layout);
        search.program().unwrap();
        let context = |entry, is_handler| Context { name: String::new(), entry, is_handler, unknown: None };
        let mut contexts = vec![context(0, false)];
        for entry in records.tasks.values() {
            search.task(*entry).unwrap();
            contexts.push(context(*entry, false));
        }
        for entry in handlers {
            search.function(*entry).unwrap();
            contexts.push(context(*entry, true));
        }
        loss(&search, &layout, &contexts).map(|loss| match loss {
            Loss::Overwritten { reader, writer, .. } => (reader, writer),
            Loss::Unclear(at) => (at, at),
        })
    }

    /// mov 50, #1; lcall 40; sjmp .
    const MAIN: (u16, &str) = (0x00, "75 50b 01 12 00 40 80 fe");

    #[test]
    fn functions_that_take_turns() {
        // The one at 40 reads its parameter and a local at 51. The one at 80 does the same: 40: mov 51, 50; mov a, 51; ret
        let turns = (0x00, "00 00 75 50b 01 12 00 40 75 50c 01 12 00 80 80 f2");
        assert_eq!(find(&[turns, (0x40, "85 50b 51b e5 51b 22"), (0x80, "85 50c 51c e5 51c 22")]), None);
        // One jumps to the other as the last thing that it does: mov a, 50; mov 50, a; ljmp 80
        assert_eq!(find(&[MAIN, (0x40, "e5 50b f5 50c 02 00 80"), (0x80, "e5 50c 22")]), None);
    }

    #[test]
    fn a_function_that_calls_another() {
        // mov 51, 50; lcall 80; mov a, 51; ret; 80: mov 51, a; ret
        let calls = (0x40, "85 50b 51b 12 00 80 e5 51b 22");
        assert_eq!(find(&[MAIN, calls, (0x80, "f5 51c 22")]), Some((0x46, 0x80)));
        // Another byte.
        assert_eq!(find(&[MAIN, calls, (0x80, "f5 52c 22")]), None);
        // Another function in between: 80: lcall 90; ret
        assert_eq!(find(&[MAIN, calls, (0x80, "12 00 90 22"), (0x90, "f5 51c 22")]), Some((0x46, 0x90)));
        // The value is not needed afterwards: lcall 80; mov 51, 50; ...
        assert_eq!(find(&[MAIN, (0x40, "12 00 80 75 51b 01 e5 51b 22"), (0x80, "f5 51c 22")]), None);
        // Only one of two ways overwrites it: jz .+2; mov 51, a; ret
        assert_eq!(find(&[MAIN, calls, (0x80, "60 02 f5 51c 22")]), Some((0x46, 0x82)));
    }

    #[test]
    fn a_parameter_that_does_not_arrive() {
        // mov 50, #1; lcall 80; lcall 40; sjmp .
        let main = (0x00, "75 50b 01 12 00 80 12 00 40 80 fe");
        let other = (0x80, "f5 50c 22");
        assert_eq!(find(&[main, (0x40, "e5 50b 22"), other]), Some((0x40, 0x80)));
        // The one at 48 reads it: 40: lcall 48; ret
        assert_eq!(find(&[main, (0x40, "12 00 48 22"), (0x48, "e5 50b 22"), other]), Some((0x48, 0x80)));
        // Nobody reads it.
        assert_eq!(find(&[main, (0x40, "22"), other]), None);
    }

    #[test]
    fn a_variable_behind_a_pointer() {
        // mov r0, #51; mov @r0, #1; lcall 80; mov a, @r0; ret. Nothing follows what becomes of the address.
        let calls = (0x40, "78 51b 76 01 12 00 80 e6 22");
        assert_eq!(find(&[MAIN, calls, (0x80, "f5 51c 22")]), Some((0x40, 0x80)));
        assert_eq!(find(&[MAIN, calls, (0x80, "22")]), None);
        // The other one writes behind a pointer: 80: mov 51, 50; lcall 40; mov a, 51; ret
        let pointer = (0x40, "78 51b 76 01 22");
        let calls = (0x80, "85 50c 51c 12 00 40 e5 51c 22");
        assert_eq!(find(&[(0x00, "75 50c 01 12 00 80 80 fe"), calls, pointer]), Some((0x86, 0x40)));
        // A function fills an array behind its parameter, and reads it with and without a pointer. That is all right,
        // whoever was there before: lcall 80; mov 50, #1; lcall 40; sjmp .
        let main = (0x00, "12 00 80 75 50b 01 12 00 40 80 fe");
        assert_eq!(find(&[main, (0x40, "78 51b 76 01 e5 51b 22"), (0x80, "75 51c 01 22")]), None);
        // But the address of the parameter itself: mov 50, #1; lcall 80; lcall 40; sjmp .
        let main = (0x00, "75 50b 01 12 00 80 12 00 40 80 fe");
        assert_eq!(find(&[main, (0x40, "78 50b e6 22"), (0x80, "f5 50c 22")]), Some((0x40, 0x80)));
        // The call comes first: lcall 80; mov r0, #51; mov @r0, #1; mov a, @r0; ret
        assert_eq!(find(&[MAIN, (0x40, "12 00 80 78 51b 76 01 e6 22"), (0x80, "f5 51c 22")]), None);
    }

    #[test]
    fn functions_of_one_object_have_their_own_parameters() {
        // lcall 80; mov 50, #1; lcall 40; sjmp .
        let main = (0x00, "12 00 80 75 50b 01 12 00 40 80 fe");
        let other = (0x80, "75 53c 01 22");
        // For the first one 53 is the first byte of an array: mov r0, #53; mov @r0, #1; mov a, 53; ret
        let array = "78 53b 76 01 e5 53b 22";
        assert_eq!(find(&[main, (0x40, array), other]), None);
        // lcall 80; lcall 60; sjmp .: for the second one it is the parameter.
        let main = (0x00, "12 00 80 12 00 60 80 fe");
        assert_eq!(find(&[main, (0x60, array), other]), Some((0x60, 0x80)));
        // Its local at 50 has nothing when it begins: mov a, 50; ret
        assert_eq!(find(&[main, (0x60, "e5 50b 22"), (0x80, "75 50c 01 22")]), None);
        // Of the function at 48, which is static, nobody knows it.
        let main = (0x00, "12 00 80 12 00 48 80 fe");
        assert_eq!(find(&[main, (0x48, "e5 50b 22"), (0x80, "75 50c 01 22")]), Some((0x48, 0x80)));
    }

    #[test]
    fn an_operand_that_is_only_a_number() {
        // Code of Rust passes a parameter this way, and that is fine: c0: mov 50, #1; lcall 40; ret
        assert_eq!(find(&[(0x00, "12 00 c0 80 fe"), (0xc0, "75 50 01 12 00 40 22"), (0x40, "e5 50b 22")]), None);
        // In an object it can be anyone's.
        assert_eq!(find(&[MAIN, (0x40, "f5 51 22")]), Some((0x40, 0x40)));
        // One value for two functions. Rust never does it, as it does not know that the places are the same.
        let twice = [(0x00, "12 00 c0 80 fe"), (0xc0, "75 50 01 12 00 40 12 00 80 22"), (0x40, "e5 50b 22")];
        assert_eq!(find(&[twice[0], twice[1], twice[2], (0x80, "e5 50c 22")]), Some((0xc0, 0xc0)));
        // Rust reads nothing there.
        assert_eq!(find(&[(0x00, "12 00 c0 80 fe"), (0xc0, "e5 50 22")]), Some((0xc0, 0xc0)));
    }

    #[test]
    fn an_assembler_can_keep_a_value_for_the_next_call() {
        // mov a, 51; inc a; mov 51, a; ret. The other one writes there in between: 40: mov 51, 50; ret
        let main = (0x00, "00 00 12 00 80 75 50b 01 12 00 40 80 f5");
        assert_eq!(find(&[main, (0x80, "e5 51c 04 f5 51c 22"), (0x40, "85 50b 51b 22")]), Some((0x80, 0x40)));
    }

    #[test]
    fn a_function_that_ends_in_another() {
        // The one at 80 goes on at 90 with its own return address: mov dptr, #90; push dpl; push dph; ret
        let calls = (0x40, "85 50b 51b 12 00 80 e5 51b 22");
        let jumps = (0x80, "90 00 90 c0 82 c0 83 22");
        assert_eq!(find(&[MAIN, calls, jumps, (0x90, "f5 51c 22")]), Some((0x46, 0x90)));
        assert_eq!(find(&[MAIN, calls, jumps, (0x90, "22")]), None);
    }

    #[test]
    fn a_task_that_gives_way_to_another() {
        // The program and the task at 20 call the switch at e0 for ever. The task uses the function at 80.
        let records =
            Records { tasks: [("a".into(), 0x20)].into(), switches: [(0xe0, 2)].into(), ..Records::default() };
        let task = [(0x20, "75 50c 01 12 00 80 12 00 e0 80 f5"), (0x80, "e5 50c 22"), (0xe0, "22")];
        let find = |program, function| find_with(&records, &[], &[program, function, task[0], task[1], task[2]]);
        let reads = (0x40, "e5 50b 22");
        // 02: mov 50, #1; lcall 40; lcall e0; sjmp 02
        assert_eq!(find((0x00, "00 00 75 50b 01 12 00 40 12 00 e0 80 f5"), reads), None);
        // 02: mov 50, #1; lcall e0; lcall 40; sjmp 02
        assert_eq!(find((0x00, "00 00 75 50b 01 12 00 e0 12 00 40 80 f5"), reads), Some((0x40, 0x20)));
    }

    #[test]
    fn a_handler_that_keeps_a_value() {
        // mov a, 51; inc a; mov 51, a; reti
        let handler = (0x80, "e5 51c 04 f5 51c 32");
        let find = |function| find_with(&Records::default(), &[0x80], &[MAIN, (0x40, function), handler]);
        assert_eq!(find("e5 50b 22"), None);
        assert_eq!(find("85 50b 51b 22"), Some((0x80, 0x40)));
    }
}
