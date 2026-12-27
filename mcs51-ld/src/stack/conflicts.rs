//! Finds functions that two contexts can run at the same time although C has their parameters or locals at fixed places,
//! handlers in C that get to Rust, and handlers that switch to another task.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::search::Search;
use super::sharing::Loss;
use super::trace::{Access, Frame, Id, Step, Trace};
use crate::map::Names;
use crate::sdcc::{Layout, Memory, Place, Shared, Variable, short};

/// Code that others can interrupt.
pub struct Context {
    /// What messages call it.
    pub name: String,
    /// Its first instruction.
    pub entry: u16,
    /// It interrupts others, wherever they are. Tasks and the program only take turns, where one calls a switch.
    pub is_handler: bool,
    /// Why nobody can follow it to its end. Then the traces have only a part of it.
    pub unknown: Option<String>,
}

/// The instruction `pop` with a direct address.
const POP: u8 = 0xd0;

/// Two contexts that use the same variable.
#[derive(Debug, PartialEq, Eq)]
pub struct Conflict {
    /// Indices of the contexts. For each one the instructions that lead there: a call, the first one of the function that
    /// it calls, a call in that function or in one that it jumps to, and so on. The last one uses the variable.
    pub sides: [(usize, Vec<u16>); 2],
    /// The variable is among the bytes that objects share, so it can be that of another object.
    is_shared: bool,
}

/// Everything that a search knows, for the questions below.
pub struct Contexts<'a> {
    search: &'a Search<'a>,
    layout: &'a Layout,
    /// The functions that no handler can interrupt.
    protected: &'a BTreeSet<u16>,
    /// The first instructions of functions: those with a symbol, and those that something calls.
    functions: BTreeSet<u16>,
    /// The functions of Rust that C passes arguments to in variables. Rust itself calls another one, which has the body.
    called: BTreeSet<u16>,
    /// The frames in which another task can go on.
    waiting: BTreeSet<Id>,
}

/// The frames that a context gets to, each with the call that leads there.
type Reached = BTreeMap<Id, Option<(Id, u16)>>;

/// The frames of a context, and where they use variables, by function.
struct Uses {
    reached: Reached,
    sites: BTreeMap<Variable, BTreeMap<u16, Site>>,
}

/// The first instruction of a function that reads a variable, or the first one that writes it if none reads it.
#[derive(Clone, Copy)]
struct Site {
    frame: Id,
    at: u16,
    reads: bool,
}

const COMPILE: &str = "\nCompile such a function as __reentrant, or call it only in critical sections and add it to \
                       [interrupts] protected in mcs51.toml";
const DECLARE: &str = "\nDeclare such a function as __reentrant in C, or call it only in critical sections and add it to \
                       [interrupts] protected in mcs51.toml";
const NO_SWITCH: &str = "\nNo task may switch to another one in such a function";

/// Which frames and instructions count.
#[derive(Clone, Copy, PartialEq)]
enum Scope {
    /// All of them.
    Any,
    /// Those that read what another context can have changed.
    Interrupted,
    /// Those of them where another task can go on.
    Waiting,
}

impl<'a> Contexts<'a> {
    pub fn new(search: &'a Search, layout: &'a Layout, protected: &'a BTreeSet<u16>, names: &Names) -> Contexts<'a> {
        let called = search.traces.values().flat_map(|trace| trace.frames.iter().map(|frame| frame.function));
        let functions = called.chain(names.functions()).collect();
        let called = layout.called.iter().flat_map(|name| names.find(name));
        let called = called.filter(|function| layout.code(*function).is_none()).collect();
        let mut contexts = Contexts { search, layout, protected, functions, called, waiting: BTreeSet::new() };
        let frames = || {
            let frames = |(entry, trace): (&u16, &'a Trace)| {
                let entry = *entry;
                trace.frames.iter().enumerate().map(move |(index, frame)| ((entry, index), frame))
            };
            search.traces.iter().flat_map(frames)
        };
        loop {
            let waits = |(id, frame): &(Id, &Frame)| {
                let is_switch = |at: &u16| search.records.switches.contains_key(at);
                let mut callees = frame.calls.iter().map(|(_, callee)| callee.id(*id));
                frame.steps.keys().any(is_switch)
                    || callees.any(|callee| is_switch(&callee.0) || contexts.waiting.contains(&callee))
            };
            let waiting = frames().filter(waits).map(|(id, _)| id).collect::<BTreeSet<_>>();
            if waiting.len() == contexts.waiting.len() {
                return contexts;
            }
            contexts.waiting = waiting;
        }
    }

    /// What is wrong, in words. `nests` says that a handler can interrupt another one. The second value is the first
    /// conflict that may be gone if the objects share no bytes.
    pub fn problems(&self, contexts: &[Context], nests: bool, names: &Names) -> (Vec<String>, Option<String>) {
        let line = |chain: &[u16]| {
            let mut functions = chain.iter().map(|at| self.name(*at, names)).collect::<Vec<_>>();
            functions.dedup();
            functions
        };
        let mut problems = Vec::new();
        for context in contexts.iter().filter(|context| context.is_handler) {
            if let Some(way) = self.way_to_switch((context.entry, 0)) {
                let calls = way.as_chunks::<2>().0.iter();
                let guesses = calls.filter(|[at, _]| !self.search.machine.is_call(*at));
                let guess = |call: &[u16; 2]| {
                    let [caller, function] = call.map(|at| self.name(at, names));
                    format!(
                        "\n{caller} calls {function} through a pointer, as far as the linker can tell: the program has the \
                         address of that function, and its parameters and result fit"
                    )
                };
                problems.push(format!(
                    "{} switches to another task: {}{}\n\
                     A handler runs on the stack of what it interrupts, and must return to it. Set a variable that a task \
                     looks at",
                    context.name,
                    line(&way).join(" -> "),
                    guesses.map(guess).collect::<String>()
                ));
            }
            if let Some(way) = self.way_to_rust(context.entry) {
                problems.push(format!(
                    "the handler of {} is in C and gets to Rust, whose registers it does not save: {}\n\
                     Write the handler in Rust, and call the rest of the C code from there",
                    context.name,
                    line(&way).join(" -> ")
                ));
            }
        }

        let frames = self.frames(contexts);
        if !frames.is_empty() {
            let what = |(context, way): &(&Context, Option<Vec<u16>>)| match way {
                Some(way) => line(way).join(" -> "),
                None => format!("not known, as {}", context.unknown.as_deref().unwrap_or("?")),
            };
            let sides = frames.iter().map(|side| format!("\n  {}: {}", side.0.name, what(side))).collect::<String>();
            problems.push(format!(
                "these switch to another task in a function of C that needs _bp, its frame pointer, afterwards. A switch \
                 does not keep it{sides}\nSwitch to another task outside of such a function"
            ));
        }

        let (mut known, mut cures) = (BTreeSet::new(), BTreeSet::new());
        let (mut shared, mut avoidable) = (Vec::new(), None);
        for Conflict { sides, is_shared } in self.conflicts(contexts, nests) {
            let chains = sides.each_ref().map(|(_, chain)| line(chain));
            let mut functions = chains.each_ref().map(|chain| chain[chain.len() - 1].clone());
            functions.sort_unstable();
            let takes_turns = sides.iter().all(|(index, _)| !contexts[*index].is_handler);
            if known.contains(&(functions.clone(), takes_turns)) {
                continue;
            }
            let [a, b] = &functions;
            let is_rust = sides[0].1.last().is_some_and(|function| self.called.contains(function));
            let (what, but) = match a == b {
                true if is_rust => (a.clone(), "C passes its arguments at a fixed place"),
                true => (a.clone(), "its parameters or locals have a fixed place"),
                false => (format!("{a} and {b}"), "these have parameters or locals at the same place"),
            };
            let what = format!("two contexts can run {what} at the same time");
            let sides = sides.iter().zip(&chains);
            let sides =
                sides.map(|((index, _), chain)| format!("\n  {}: {}", contexts[*index].name, chain.join(" -> ")));
            let sides = sides.collect::<String>();
            if is_shared {
                avoidable.get_or_insert(what + &sides);
                continue;
            }
            shared.push(format!("{what}, but {but}{sides}"));
            known.insert((functions, takes_turns));
            // Only a function of C can go on with other values after a switch.
            cures.insert(match (takes_turns, is_rust) {
                (true, _) => NO_SWITCH,
                (false, true) => DECLARE,
                (false, false) => COMPILE,
            });
        }
        if let Some(last) = shared.last_mut() {
            cures.into_iter().for_each(|cure| *last += cure);
        }
        problems.extend(shared);
        (problems, avoidable)
    }

    /// Why the objects cannot share the bytes, in words.
    pub fn loss(&self, loss: Loss, shared: &Shared, names: &Names) -> String {
        match loss {
            Loss::Overwritten { reader, writer, objects } => {
                let [needed, other] = objects.map(|object| &shared.objects[object].name);
                format!(
                    "{} writes to variables of {other}, over those of {needed} that {} still needs",
                    self.name(writer, names),
                    self.name(reader, names)
                )
            }
            Loss::Unclear(at) => {
                format!("nothing says whose variable {} uses at {at:#06x}", self.name(at, names))
            }
        }
    }

    /// Where the function with the instruction at `at` begins. A frame can have several: SDCC ends a function with a jump
    /// to the one that it calls last.
    fn function(&self, at: u16) -> u16 {
        self.functions.range(..=at).next_back().copied().unwrap_or(0)
    }

    /// The function with the instruction at `at`. An object of SDCC has no symbol for one that is `static`.
    fn name(&self, at: u16, names: &Names) -> String {
        let (start, name) = names.before(at).unwrap_or((0, "?"));
        let function = self.function(at);
        match self.layout.code(at) {
            Some(code) if function > start || name.starts_with('.') => {
                format!("a static function in {} ({function:#06x})", short(&code.object))
            }
            _ => name.into(),
        }
    }

    /// Two contexts that use the same variable, for each function that both of them run. If they run different ones with an
    /// overlay, that is one conflict. `nests` says that a handler can interrupt another one.
    pub fn conflicts(&self, contexts: &[Context], nests: bool) -> Vec<Conflict> {
        let uses = |scope| contexts.iter().map(|context| self.uses(context.entry, scope)).collect::<Vec<_>>();
        let [any, interrupted, waiting] = [Scope::Any, Scope::Interrupted, Scope::Waiting].map(uses);
        let bytes = self.layout.shared.as_ref().map(|shared| Variable::Overlay(shared.place.start as u16));
        let mut conflicts = Vec::new();
        for (first, one) in contexts.iter().enumerate() {
            for (second, other) in contexts.iter().enumerate().filter(|(second, _)| *second != first) {
                // The first one is where the second one takes over.
                let victims = match (one.is_handler, other.is_handler) {
                    (false, false) => &waiting[first],
                    (false, true) => &interrupted[first],
                    (true, true) if nests => &interrupted[first],
                    (true, _) => continue,
                };
                for (variable, sites) in &victims.sites {
                    let Some(others) = any[second].sites.get(variable) else { continue };
                    let shared = sites.iter().filter_map(|(function, site)| Some((site, others.get(function)?)));
                    let mut pairs = shared.collect::<Vec<_>>();
                    if pairs.is_empty() && matches!(variable, Variable::Overlay(_)) {
                        // One of the other pairs is enough: there can be many, and the cure is the same.
                        // Who only writes a parameter has passed it to the function that has it.
                        let other = others.values().find(|site| site.reads).or(others.values().next());
                        pairs.extend(sites.values().next().zip(other));
                    }
                    conflicts.extend(pairs.into_iter().map(|(site, other)| {
                        let mut sides = [
                            (first, self.chain(&victims.reached, site.frame, site.at)),
                            (second, self.chain(&any[second].reached, other.frame, other.at)),
                        ];
                        sides.sort_unstable();
                        Conflict { sides, is_shared: bytes == Some(*variable) }
                    }));
                }
            }
        }
        conflicts
    }

    /// Where the handler at `entry` gets to code that is not from SDCC, if the handler itself is in C. The instructions
    /// are as in [`Conflict`].
    pub fn way_to_rust(&self, entry: u16) -> Option<Vec<u16>> {
        let (reached, order) = self.reach((entry, 0), &BTreeSet::new());
        let first = &self.frame((entry, 0))?.steps;
        let is_rust = |at: &u16| self.layout.code(*at).is_none();
        // The vector can come from Rust. It has a jump to the handler.
        let handler = first.get(&entry)?.next.first().filter(|_| is_rust(&entry)).unwrap_or(&entry);
        if !self.layout.code(*handler)?.is_c {
            return None;
        }
        order.iter().find_map(|id| {
            let at = *self.steps(*id, &BTreeSet::new()).iter().find(|at| is_rust(at) && **at != entry)?;
            Some(self.chain(&reached, *id, at))
        })
    }

    /// Where the code from the frame `id` on gets to a switch. The instructions are as in [`Conflict`].
    fn way_to_switch(&self, id: Id) -> Option<Vec<u16>> {
        let (reached, order) = self.reach(id, &BTreeSet::new());
        order.iter().find_map(|id| {
            let at = *self.frame(*id)?.steps.keys().find(|at| self.search.records.switches.contains_key(at))?;
            Some(self.chain(&reached, *id, at))
        })
    }

    /// The contexts that switch to another task where a function of C needs the frame pointer afterwards, each with the way
    /// to the switch as in [`Conflict`]. Empty if only one does: the others leave the frame pointer as it is. Without a way
    /// if nobody knows whether that context does it too.
    fn frames<'c>(&self, contexts: &'c [Context]) -> Vec<(&'c Context, Option<Vec<u16>>)> {
        let tasks = contexts.iter().filter(|context| !context.is_handler);
        let ways = tasks.map(|context| (context, self.way_from_frame(context.entry)));
        let ways = ways.filter(|(context, way)| way.is_some() || context.unknown.is_some()).collect::<Vec<_>>();
        if ways.len() > 1 && ways.iter().any(|(_, way)| way.is_some()) { ways } else { Vec::new() }
    }

    /// Where the context at `entry` switches while a function of C has changed the frame pointer.
    fn way_from_frame(&self, entry: u16) -> Option<Vec<u16>> {
        let (reached, order) = self.reach((entry, 0), &BTreeSet::new());
        order.iter().filter(|id| self.waiting.contains(id)).find_map(|id| {
            let frame = self.frame(*id)?;
            let changed = self.with_frame_pointer_changed(frame);
            if let Some(at) = changed.iter().find(|at| self.search.records.switches.contains_key(at)) {
                return Some(self.chain(&reached, *id, *at));
            }
            let mut calls = frame.calls.iter().filter(|(at, _)| changed.contains(at));
            calls.find_map(|(at, callee)| {
                let callee = callee.id(*id);
                let way = self.way_to_switch(callee)?;
                Some([self.chain(&reached, *id, *at), vec![self.frame(callee)?.function], way].concat())
            })
        })
    }

    /// The instructions of a frame between those with which a function of C sets the frame pointer and the `pop` that gives
    /// the caller its value back.
    fn with_frame_pointer_changed(&self, frame: &Frame) -> BTreeSet<u16> {
        let writes = |step: &Step| {
            step.uses
                .iter()
                .any(|(place, access)| Some(*place) == self.layout.frame_pointer && *access == Access::Write)
        };
        let is_end = |at: &u16| self.search.machine.byte(*at) == Ok(POP) && frame.steps.get(at).is_some_and(writes);
        let mut waiting =
            frame.steps.iter().filter(|(at, step)| writes(step) && !is_end(at)).map(|(at, _)| *at).collect::<Vec<_>>();
        let mut found = BTreeSet::new();
        while let Some(at) = waiting.pop() {
            let next = frame.steps.get(&at).into_iter().flat_map(|step| &step.next);
            waiting.extend(next.filter(|next| !is_end(next) && found.insert(**next)));
        }
        found
    }

    /// The way to an instruction in a frame, as in [`Conflict`].
    fn chain(&self, reached: &Reached, mut id: Id, at: u16) -> Vec<u16> {
        let mut chain = vec![at];
        while let Some(Some((caller, at))) = reached.get(&id) {
            chain.extend(self.frame(id).map(|frame| frame.function));
            chain.push(*at);
            id = *caller;
        }
        chain.reverse();
        chain
    }

    fn frame(&self, (entry, index): Id) -> Option<&Frame> {
        self.search.traces.get(&entry)?.frames.get(index)
    }

    /// The instructions of a frame, without the functions that it jumps to if they are among `leave_out`.
    fn steps(&self, id: Id, leave_out: &BTreeSet<u16>) -> BTreeSet<u16> {
        let Some(frame) = self.frame(id) else { return BTreeSet::new() };
        let mut found = BTreeSet::from([frame.function]);
        let mut waiting = vec![frame.function];
        while let Some(at) = waiting.pop() {
            let next = frame.steps.get(&at).into_iter().flat_map(|step| &step.next);
            waiting.extend(next.filter(|next| !leave_out.contains(next) && found.insert(**next)));
        }
        found
    }

    /// The frames that run from the frame `first` on, and their order by the number of calls.
    fn reach(&self, first: Id, leave_out: &BTreeSet<u16>) -> (Reached, Vec<Id>) {
        let (mut reached, mut order) = (Reached::from([(first, None)]), Vec::new());
        let mut waiting = VecDeque::from([first]);
        while let Some(id) = waiting.pop_front() {
            let Some(frame) = self.frame(id) else { continue };
            order.push(id);
            let steps = self.steps(id, leave_out);
            for (at, callee) in frame.calls.iter().filter(|(at, _)| steps.contains(at)) {
                let callee = callee.id(id);
                let is_left_out = self.frame(callee).is_some_and(|frame| leave_out.contains(&frame.function));
                if let Entry::Vacant(place) = reached.entry(callee)
                    && !is_left_out
                {
                    place.insert(Some((id, *at)));
                    waiting.push_back(callee);
                }
            }
        }
        (reached, order)
    }

    fn uses(&self, entry: u16, scope: Scope) -> Uses {
        let nothing = BTreeSet::new();
        // A function that switches lets others go on, whether interrupts can come or not.
        let leave_out = if scope == Scope::Interrupted { self.protected } else { &nothing };
        let (reached, order) = self.reach((entry, 0), leave_out);
        let mut sites = BTreeMap::<_, BTreeMap<_, _>>::new();
        for id in order {
            let Some(frame) = self.frame(id).filter(|_| scope != Scope::Waiting || self.waiting.contains(&id)) else {
                continue;
            };
            for (variable, at, reads) in self.sites(frame, &self.steps(id, leave_out), scope) {
                let site = Site { frame: id, at, reads };
                let first = sites.entry(variable).or_default().entry(self.function(at)).or_insert(site);
                if reads && !first.reads {
                    *first = site;
                }
            }
        }
        Uses { reached, sites }
    }

    /// The parameters and locals that these `steps` of a frame use, each with the instruction for a [`Site`] and whether it
    /// reads.
    fn sites(&self, frame: &Frame, steps: &BTreeSet<u16>, scope: Scope) -> Vec<(Variable, u16, bool)> {
        let mut places = BTreeMap::<(Place, u16), Vec<(u16, Access)>>::new();
        for (at, step) in frame.steps.iter().filter(|(at, _)| steps.contains(at)) {
            let mut add = |place, access| places.entry((place, self.function(*at))).or_default().push((*at, access));
            step.uses.iter().for_each(|(place, access)| add(*place, *access));
        }
        let site = |((place, _), uses): ((Place, u16), Vec<(u16, Access)>)| {
            let first = |access: &[Access]| uses.iter().find(|(_, a)| access.contains(a)).map(|(at, _)| *at);
            let passed = first(&[Access::Address]);
            let read = passed.or(first(&[Access::Read, Access::Change]));
            let written = first(&[Access::Write, Access::Change]);
            let variable = self.layout.variable(place)?;
            let at = match variable {
                Variable::Overlay(_) | Variable::Parameter(_) if scope == Scope::Any => read.or(written),
                Variable::Overlay(_) | Variable::Parameter(_) => read,
                // Only a static variable has a value before the function gives it one.
                Variable::Unnamed(_) => passed.or(read.filter(|_| written.is_some() && !arrives(frame, &uses))),
            };
            Some((variable, at?, read.is_some()))
        };
        // Such a function reads its arguments before it calls anything, and C writes them after all other calls. So no
        // other task goes on between the two. The function stands for the variables.
        let called = self.called.intersection(steps).filter(|_| scope != Scope::Waiting);
        let called = called.map(|function| (Variable::Parameter((Memory::Code, *function)), *function, true));
        places.into_iter().filter_map(site).chain(called).collect()
    }
}

/// Whether what a variable has when the function begins gets to one of its `uses`.
fn arrives(frame: &Frame, uses: &[(u16, Access)]) -> bool {
    // The first use of an instruction counts, and that is a read.
    let uses = uses.iter().rev().copied().collect::<BTreeMap<_, _>>();
    let (mut waiting, mut seen) = (vec![frame.function], BTreeSet::from([frame.function]));
    while let Some(at) = waiting.pop() {
        match uses.get(&at) {
            Some(Access::Read | Access::Change) => return true,
            Some(Access::Write) => {}
            Some(Access::Address) | None => {
                let next = frame.steps.get(&at).into_iter().flat_map(|step| &step.next);
                waiting.extend(next.filter(|next| seen.insert(**next)));
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elf::Chunk;
    use crate::profile::Span;
    use crate::sdcc::Part;
    use crate::stack::calls::Records;
    use crate::stack::machine::Machine;

    /// Code by address, in hexadecimal.
    type Code<'a> = &'a [(u16, &'a str)];

    /// The function at 20 for the program at 00 and the handler at 10.
    const BOTH: Code = &[(0x00, "12 00 20 80 fe"), (0x10, "12 00 20 32")];
    /// Internal RAM of C: variables from 50 on, and the parameters and locals of several functions from 58 on.
    const VARIABLES: u16 = 0x50;
    const OVERLAY: u16 = 0x58;

    fn context(entry: u16, is_handler: bool) -> Context {
        Context { name: String::new(), entry, is_handler, unknown: None }
    }

    fn image(code: &[Code]) -> Vec<Chunk> {
        let mut bytes = vec![0; 0x100];
        for (at, text) in code.concat() {
            let digits = text.split_whitespace().map(|byte| u8::from_str_radix(byte, 16).unwrap());
            digits.enumerate().for_each(|(i, byte)| bytes[usize::from(at) + i] = byte);
        }
        vec![Chunk { address: 0, bytes }]
    }

    /// All code below 80 comes from C. `symbols` are those of the variables, with `true` for a parameter, `addresses` the
    /// places in CODE with the address of the first one.
    fn layout(symbols: &[(u32, bool)], addresses: &[u32]) -> Layout {
        let part = |mark: &str, memory, size| Part {
            section: String::new(),
            mark: mark.into(),
            memory,
            size,
            is_overlay: mark == "overlay",
            symbols: Vec::new(),
            variables: Vec::new(),
            outside: Vec::new(),
        };
        let variables = addresses.iter().map(|at| (*at, 1, 0)).collect();
        let name = |is_parameter: &bool| if *is_parameter { "_f_PARM_2" } else { "_x" }.to_string();
        let symbols = symbols.iter().map(|(at, is_parameter)| (*at, name(is_parameter)));
        let parts = [
            Part { variables, ..part("code", Memory::Code, 0x80) },
            Part { symbols: symbols.collect(), ..part("variables", Memory::Data, 8) },
            part("overlay", Memory::Data, 4),
        ];
        let mut layout = Layout::default();
        layout.add("a.rel", true, &parts, |mark| match mark {
            "code" => Some(0),
            "variables" => Some(VARIABLES.into()),
            _ => Some(OVERLAY.into()),
        });
        layout
    }

    fn with<T>(records: Records, layout: &Layout, code: &[Code], ask: impl FnOnce(&mut Search) -> T) -> T {
        let image = image(code);
        let machine = Machine { code: &image, registers: Span::new(0x30, 0x48), priority_registers: &[] };
        let mut search = Search::new(machine, 0, &records);
        search.layout = Some(layout);
        search.program().unwrap();
        ask(&mut search)
    }

    /// The instructions of the program and of the handler at 10 that use the same variable.
    fn conflicts(protected: &[u16], layout: &Layout, code: &[Code]) -> BTreeSet<[u16; 2]> {
        let contexts = [(0x00, false), (0x10, true)].map(|(entry, is_handler)| context(entry, is_handler));
        with(Records::default(), layout, code, |search| {
            search.function(0x10).unwrap();
            let protected = protected.iter().copied().collect();
            let contexts = Contexts::new(search, layout, &protected, &Names::parse("")).conflicts(&contexts, false);
            contexts.iter().map(|conflict| conflict.sides.each_ref().map(|(_, chain)| chain[chain.len() - 1])).collect()
        })
    }

    #[test]
    fn two_contexts_in_a_function_with_locals_at_fixed_places() {
        let plain = layout(&[], &[]);
        // mov 50, r7; nop; mov a, 50; ret
        assert_eq!(conflicts(&[], &plain, &[BOTH, &[(0x20, "8f 50 00 e5 50 22")]]), BTreeSet::from([[0x23, 0x23]]));
        // push 7; pop 7; ret
        assert_eq!(conflicts(&[], &plain, &[BOTH, &[(0x20, "c0 07 d0 07 22")]]), BTreeSet::new());
        // It has the value from before, so it is no local: inc 50; mov a, 50; ret
        assert_eq!(conflicts(&[], &plain, &[BOTH, &[(0x20, "05 50 e5 50 22")]]), BTreeSet::new());
        // jz 24; mov 50, r7; 24: mov a, 50; ret
        assert_eq!(conflicts(&[], &plain, &[BOTH, &[(0x20, "60 02 8f 50 e5 50 22")]]), BTreeSet::new());
        // Nothing reads it.
        assert_eq!(conflicts(&[], &plain, &[BOTH, &[(0x20, "8f 50 22")]]), BTreeSet::new());
        // A handler of the same function that nothing interrupts.
        assert_eq!(conflicts(&[0x20], &plain, &[BOTH, &[(0x20, "8f 50 e5 50 22")]]), BTreeSet::new());
    }

    #[test]
    fn symbols_say_what_is_a_parameter_and_what_is_no_local() {
        // mov a, 50; ret
        let reads = &[(0x20, "e5 50 22")];
        assert_eq!(conflicts(&[], &layout(&[(0, true)], &[]), &[BOTH, reads]), BTreeSet::from([[0x20, 0x20]]));
        assert_eq!(conflicts(&[], &layout(&[(0, false)], &[]), &[BOTH, reads]), BTreeSet::new());
        // mov 50, r7; mov a, 50; ret
        let writes = &[(0x20, "8f 50 e5 50 22")];
        assert_eq!(conflicts(&[], &layout(&[(0, false)], &[]), &[BOTH, writes]), BTreeSet::new());
    }

    #[test]
    fn a_variable_whose_address_goes_to_another_function() {
        let layout = layout(&[], &[0x21]);
        // mov r0, #50; lcall 30; ret; 30: mov @r0, #1; ret
        assert_eq!(
            conflicts(&[], &layout, &[BOTH, &[(0x20, "78 50 12 00 30 22"), (0x30, "76 01 22")]]),
            BTreeSet::from([[0x20, 0x20]])
        );
        // mov r0, #50; acall 30 or ajmp 30; mov @r0, #1; ret: what follows a call or jump may have another r0
        for leaves in ["11 30", "01 30"] {
            let code = format!("78 50 {leaves} 76 01 22");
            assert_eq!(
                conflicts(&[], &layout, &[BOTH, &[(0x20, &code), (0x30, "22")]]),
                BTreeSet::from([[0x20, 0x20]])
            );
        }
        // mov r0, #50; clr a; add a, @r0; ret
        assert_eq!(conflicts(&[], &layout, &[BOTH, &[(0x20, "78 50 e4 26 22")]]), BTreeSet::new());
        // mov r0, #50; mov @r0, a; nop; mov a, @r0; ret
        assert_eq!(conflicts(&[], &layout, &[BOTH, &[(0x20, "78 50 f6 00 e6 22")]]), BTreeSet::from([[0x24, 0x24]]));
    }

    #[test]
    fn two_functions_with_their_locals_at_the_same_place() {
        let layout = layout(&[], &[]);
        let two: Code = &[(0x00, "12 00 20 80 fe"), (0x10, "12 00 28 32")];
        // 20: mov 58, r7; mov a, 58; ret; 28: mov 59, r7; mov a, 59; ret
        assert_eq!(
            conflicts(&[], &layout, &[two, &[(0x20, "8f 58 e5 58 22"), (0x28, "8f 59 e5 59 22")]]),
            BTreeSet::from([[0x22, 0x2a]])
        );
        // Elsewhere only a static variable has two functions.
        let functions: Code = &[(0x20, "8f 50 e5 50 22"), (0x28, "8f 50 e5 50 22")];
        assert_eq!(conflicts(&[], &layout, &[two, functions]), BTreeSet::new());
        // A function that both run says more: lcall 28; lcall 20; sjmp .
        let shared: Code = &[(0x00, "12 00 28 12 00 20 80 fe"), (0x10, "12 00 20 32")];
        assert_eq!(
            conflicts(&[], &layout, &[shared, &[(0x20, "8f 58 e5 58 22"), (0x28, "8f 59 e5 59 22")]]),
            BTreeSet::from([[0x22, 0x22]])
        );
        // The handler writes the parameter of 28. That function has it, not the handler.
        let passes: Code = &[(0x00, "12 00 20 80 fe"), (0x10, "75 58 01 12 00 28 32")];
        assert_eq!(
            conflicts(&[], &layout, &[passes, &[(0x20, "8f 58 e5 58 22"), (0x28, "e5 58 22")]]),
            BTreeSet::from([[0x22, 0x28]])
        );
        // The program has written the parameter for a function that is protected.
        let calls: Code = &[(0x00, "75 58 01 12 00 20 80 fe"), (0x10, "12 00 28 32")];
        let functions: Code = &[(0x20, "e5 58 22"), (0x28, "8f 59 e5 59 22")];
        assert_eq!(conflicts(&[], &layout, &[calls, functions]), BTreeSet::from([[0x20, 0x2a]]));
        assert_eq!(conflicts(&[0x20], &layout, &[calls, functions]), BTreeSet::new());
    }

    #[test]
    fn a_handler_does_harm_only_to_what_it_interrupts() {
        let layout = layout(&[], &[]);
        // ret; mov 59, r7; mov a, 59; ret
        let functions: Code = &[(0x20, "22"), (0x28, "8f 59 e5 59 22")];
        // Nobody reads the parameter that the program writes: mov 58, #1; lcall 20; sjmp .
        let program: Code = &[(0x00, "75 58 01 12 00 20 80 fe"), (0x10, "12 00 28 32")];
        assert_eq!(conflicts(&[], &layout, &[program, functions]), BTreeSet::new());
        // The handler does the same, to a local of the program.
        let handler: Code = &[(0x00, "12 00 28 80 fe"), (0x10, "75 58 01 12 00 20 32")];
        assert_eq!(conflicts(&[], &layout, &[handler, functions]), BTreeSet::from([[0x2a, 0x10]]));
        // The function of the handler is protected, but the one that it interrupts is not.
        let functions: Code = &[(0x20, "8f 58 e5 58 22"), (0x28, "8f 59 e5 59 22")];
        let both: Code = &[(0x00, "12 00 20 12 00 28 80 fe"), (0x10, "12 00 20 32")];
        assert_eq!(conflicts(&[0x20], &layout, &[both, functions]), BTreeSet::from([[0x2a, 0x22]]));
        assert_eq!(conflicts(&[0x20, 0x28], &layout, &[both, functions]), BTreeSet::new());
    }

    #[test]
    fn all_functions_that_two_contexts_run() {
        // lcall 20; lcall 28; and so on
        let both: Code = &[(0x00, "12 00 20 12 00 28 80 fe"), (0x10, "12 00 20 12 00 28 32")];
        let functions: Code = &[(0x20, "8f 58 e5 58 22"), (0x28, "8f 59 e5 59 22")];
        let expected = BTreeSet::from([[0x22, 0x22], [0x2a, 0x2a]]);
        assert_eq!(conflicts(&[], &layout(&[], &[]), &[both, functions]), expected);
    }

    #[test]
    fn functions_that_end_with_a_jump_to_the_same_one() {
        // lcall 20; sjmp .; 10: lcall 28; reti; 20: mov 50, #1; ljmp 30; 28: mov 50, #2; ljmp 30
        let calls: Code = &[(0x00, "12 00 20 80 fe"), (0x10, "12 00 28 32")];
        let jumps: Code = &[(0x20, "75 50 01 02 00 30"), (0x28, "75 50 02 02 00 30")];
        // nop; mov a, 50; ret
        let reads: Code = &[(0x30, "00 e5 50 22")];
        let layout = layout(&[(0, true)], &[]);
        assert_eq!(conflicts(&[], &layout, &[calls, jumps, reads]), BTreeSet::from([[0x31, 0x31]]));
        assert_eq!(conflicts(&[0x30], &layout, &[calls, jumps, reads]), BTreeSet::new());
    }

    #[test]
    fn a_function_of_rust_with_arguments_from_c() {
        // lcall 20; sjmp .; 10: lcall 28; reti; 28: ljmp 90
        let calls: Code = &[(0x00, "12 00 20 80 fe"), (0x10, "12 00 28 32"), (0x28, "02 00 90"), (0x90, "22")];
        let symbol = |at, name| format!("{at:8x} {at:8x} {:8x}     1 CODE {:24}{name}\n", 1, "");
        let names = Names::parse(&[symbol(0x60, "_c"), symbol(0x90, "_g")].concat());
        let part = |mark: &str, outside| Part {
            section: String::new(),
            mark: mark.into(),
            memory: Memory::Code,
            size: 0x80,
            is_overlay: false,
            symbols: Vec::new(),
            variables: Vec::new(),
            outside,
        };
        let conflicts = |variable: &str, protected: &[u16], code: Code| {
            let mut layout = Layout::default();
            layout.add("a.rel", true, &[part("code", vec![(0x21, variable.into())])], |_| Some(0));
            let records = Records { switches: [(0x40, 2)].into(), ..Records::default() };
            with(records, &layout, &[calls, code], |search| {
                search.function(0x10).unwrap();
                let protected = protected.iter().copied().collect();
                let contexts = Contexts::new(search, &layout, &protected, &names);
                let found = |second| {
                    let conflicts = contexts.conflicts(&[context(0x00, false), second], false);
                    conflicts.into_iter().map(|conflict| conflict.sides.map(|(_, chain)| chain)).collect::<Vec<_>>()
                };
                (found(context(0x10, true)), found(context(0x10, false)))
            })
        };
        // lcall 90; ret
        let direct: Code = &[(0x20, "12 00 90 22")];
        let sides = [vec![0x00, 0x20, 0x20, 0x90, 0x90], vec![0x10, 0x28, 0x90]];
        // Tasks change places only elsewhere.
        assert_eq!(conflicts("_g_PARM_2", &[], direct), (vec![sides], vec![]));
        assert_eq!(conflicts("_g_PARM_2", &[0x90], direct), (vec![], vec![]));
        // It has its arguments in registers or on the stack.
        assert_eq!(conflicts("_h_PARM_2", &[], direct), (vec![], vec![]));
        // A function of C says itself what it reads: 20: lcall 60; ret; 28: ljmp 60
        let in_c: Code = &[(0x20, "12 00 60 22"), (0x28, "02 00 60"), (0x60, "22")];
        assert_eq!(conflicts("_c_PARM_2", &[], in_c), (vec![], vec![]));
        // 90: lcall 40; ret
        let waits: Code = &[(0x20, "12 00 90 22"), (0x90, "12 00 40 22"), (0x40, "c5 81 22")];
        assert!(conflicts("_g_PARM_2", &[], waits).1.is_empty());
    }

    #[test]
    fn a_function_that_begins_behind_an_address() {
        // What SDCC makes of `pointer(x)`: lcall 28; sjmp 30 or ajmp 30; 28: push; push; mov dpl, 50; ret; 30: ret
        for calls in ["8f 50 00 12 00 28 80 06", "8f 50 00 12 00 28 01 30"] {
            let code: Code = &[(0x20, calls), (0x28, "c0 51 c0 52 85 50 82 22"), (0x30, "22")];
            let records = Records { unlisted: BTreeSet::from([0x40]), ..Records::default() };
            let layout = layout(&[], &[]);
            let contexts = [(0x00, false), (0x10, true)].map(|(entry, is_handler)| context(entry, is_handler));
            with(records, &layout, &[BOTH, code, &[(0x40, "22")]], |search| {
                search.function(0x10).unwrap();
                let protected = BTreeSet::new();
                let conflicts =
                    Contexts::new(search, &layout, &protected, &Names::parse("")).conflicts(&contexts, false);
                assert_eq!(
                    conflicts,
                    [Conflict { sides: [(0, vec![0x00, 0x20, 0x2c]), (1, vec![0x10, 0x20, 0x2c])], is_shared: false }]
                );
            });
        }
    }

    #[test]
    fn tasks_change_places_only_at_a_switch() {
        let contexts = [0x00, 0x10].map(|entry| context(entry, false));
        let tasks: Code = &[(0x00, "12 00 20 80 fe"), (0x10, "12 00 20 80 fb"), (0x40, "c5 81 22")];
        let is_fine = |code: Code| {
            let records = Records { switches: [(0x40, 2)].into(), ..Records::default() };
            let layout = layout(&[], &[]);
            with(records, &layout, &[tasks, code], |search| {
                search.task(0x10).unwrap();
                let [none, all] = [vec![], vec![0x20]].map(BTreeSet::from_iter);
                let conflicts = |protected| {
                    Contexts::new(search, &layout, protected, &Names::parse("")).conflicts(&contexts, false)
                };
                // It is the function itself that lets the others go on.
                assert_eq!(conflicts(&none), conflicts(&all));
                conflicts(&none).is_empty()
            })
        };
        // mov 50, r7; mov a, 50; ret
        assert!(is_fine(&[(0x20, "8f 50 e5 50 22")]));
        // mov 50, r7; lcall 40; mov a, 50; ret
        assert!(!is_fine(&[(0x20, "8f 50 12 00 40 e5 50 22")]));
        // The same through another function: mov 50, r7; lcall 28; mov a, 50; ret; 28: ljmp 40
        assert!(!is_fine(&[(0x20, "8f 50 12 00 28 e5 50 22"), (0x28, "02 00 40")]));
    }

    #[test]
    fn tasks_that_need_the_frame_pointer_after_a_switch() {
        /// Functions of C with a frame: push 28; mov 28, sp; lcall 40; mov sp, 28; pop 28; ret
        const WAITS: &str = "c0 28 85 81 28 12 00 40 85 28 81 d0 28 22";
        // The same without a call.
        const WORKS: &str = "c0 28 85 81 28 00 00 00 85 28 81 d0 28 22";
        let tasks: Code = &[(0x00, "12 00 20 80 fe"), (0x40, "c5 81 22"), (0x50, WAITS), (0x60, WORKS)];
        let frames = |blink: &str, function: &str, unknown: Option<&str>| {
            let records = Records { switches: [(0x40, 2)].into(), ..Records::default() };
            let mut layout = layout(&[], &[]);
            layout.frame_pointer = Some((Memory::Data, 0x28));
            with(records, &layout, &[tasks, &[(0x10, blink), (0x20, function)]], |search| {
                search.task(0x10).unwrap();
                let blink = Context { unknown: unknown.map(String::from), ..context(0x10, false) };
                let (contexts, protected) = ([context(0x00, false), blink], BTreeSet::new());
                let frames = Contexts::new(search, &layout, &protected, &Names::parse("")).frames(&contexts);
                frames.into_iter().map(|(context, way)| (context.entry, way)).collect::<Vec<_>>()
            })
        };
        // lcall 50; sjmp 10
        let waits = "12 00 50 80 fb";
        let main = (0x00, Some(vec![0x00, 0x20, 0x25, 0x40, 0x40]));
        assert_eq!(frames(waits, WAITS, None), [main.clone(), (0x10, Some(vec![0x10, 0x50, 0x55, 0x40, 0x40]))]);
        // The task switches itself, or has a function with a frame that does not wait. Then only main needs its value.
        assert_eq!(frames("12 00 40 80 fb", WAITS, None), []);
        assert_eq!(frames("12 00 60 12 00 40 80 f8", WAITS, None), []);
        // Nobody knows what else the task does.
        assert_eq!(frames("12 00 40 80 fb", WAITS, Some("it is too complex")), [main, (0x10, None)]);
        assert_eq!(frames("12 00 40 80 fb", WORKS, Some("it is too complex")), []);
        // A function without a frame that ends with a jump to one with a frame: ljmp 50
        let task = (0x10, Some(vec![0x10, 0x50, 0x55, 0x40, 0x40]));
        assert_eq!(frames(waits, "02 00 50", None), [(0x00, Some(vec![0x00, 0x20, 0x55, 0x40, 0x40])), task]);
        // It has waited before it goes there: lcall 40; ljmp 60
        assert_eq!(frames(waits, "12 00 40 02 00 60", None), []);
    }

    #[test]
    fn a_handler_in_c_that_gets_to_rust() {
        let way = |code: Code| {
            let layout = layout(&[], &[]);
            with(Records::default(), &layout, &[&[(0x00, "00 80 fe")], code], |search| {
                search.function(0x90).unwrap();
                let protected = BTreeSet::new();
                Contexts::new(search, &layout, &protected, &Names::parse("")).way_to_rust(0x90)
            })
        };
        // The vector at 90 is from Rust.
        assert_eq!(way(&[(0x90, "02 00 10"), (0x10, "12 00 20 32"), (0x20, "22")]), None);
        assert_eq!(
            way(&[(0x90, "02 00 10"), (0x10, "12 00 20 32"), (0x20, "02 00 a0"), (0xa0, "22")]),
            Some(vec![0x10, 0x20, 0xa0])
        );
        // A handler in Rust can call C, and this Rust.
        assert_eq!(way(&[(0x90, "02 00 a0"), (0xa0, "12 00 20 32"), (0x20, "22")]), None);
    }
}
