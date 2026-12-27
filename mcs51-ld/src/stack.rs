//! How much stack a linked program needs: main and each task, with the handlers of interrupts on top.
//!
//! The answer comes from the machine code of the image, so compiled code, the startup code, the runtime library and
//! assembly are all alike.

mod calls;
mod conflicts;
mod machine;
mod search;
mod sharing;
mod trace;

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write};

use crate::elf::Elf;
use crate::map::Names;
use crate::profile::{Address, Profile};
use crate::script;
use crate::sdcc::Layout;
use conflicts::Contexts;
use machine::Machine;
pub use machine::length;
use search::{Link, Search, Unknown, Why};

/// Code that has a stack of its own.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Context {
    /// The startup code and `main`.
    Program,
    /// The task of this name.
    Task(String),
}

impl fmt::Display for Context {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Context::Program => f.write_str("program"),
            Context::Task(name) => write!(f, "task {name}"),
        }
    }
}

/// The stacks that a program needs. The errors say what its machine code leaves open.
pub struct Need {
    contexts: BTreeMap<Context, Result<Chain, String>>,
    handlers: Result<Handlers, String>,
    locals: Vec<Locals>,
    /// What goes wrong between contexts.
    pub conflicts: Vec<String>,
    /// Where nobody can tell whether something does.
    pub warnings: Vec<String>,
    /// Why objects cannot share the bytes that they share in this program.
    pub unshared: Option<Reason>,
}

/// The locals of a function that have no fixed place in XDATA.
struct Locals {
    function: String,
    bytes: u16,
    why: String,
}

/// Why objects do not share the place of their `OSEG`.
#[derive(Clone)]
pub struct Reason {
    pub why: String,
    /// What to do about it. It is only worth the trouble if the internal RAM is too small.
    pub cure: &'static str,
}

/// The handlers of interrupts. They run on the stack that is in use when the interrupt comes.
struct Handlers {
    /// With their names.
    chains: Vec<(String, Chain)>,
    /// How many can run at once.
    at_once: usize,
    /// Why it is this number.
    reason: String,
    /// Those that let others in before they are done, themselves included.
    lets_in: Option<String>,
}

/// The deepest chain of calls: the functions and the bytes that each has on the stack.
struct Chain(Vec<(String, u16)>);

/// Bytes of an address on the stack: the one where a task begins, until it runs, or the one where an interrupt came.
const ADDRESS: u16 = 2;

impl Chain {
    /// Code that belongs to a function without being one, such as the jump behind a call through a pointer, counts as a
    /// part of it.
    fn new(links: &[Link], names: &Names) -> Chain {
        let mut functions = Vec::<(String, u16)>::new();
        for link in links {
            let name = names.at(link.at);
            match functions.last_mut() {
                Some((last, bytes)) if last == name => *bytes += link.bytes,
                _ => functions.push((name.to_string(), link.bytes)),
            }
        }
        Chain(functions)
    }

    fn bytes(&self) -> u16 {
        self.0.iter().map(|(_, bytes)| bytes).sum()
    }
}

impl Handlers {
    /// Those of the deepest handlers that can run at once.
    fn bytes(&self) -> u32 {
        let mut handlers = self.chains.iter().map(|(_, chain)| u32::from(chain.bytes())).collect::<Vec<_>>();
        handlers.sort_unstable_by(|a, b| b.cmp(a));
        handlers.iter().take(self.at_once).sum()
    }
}

impl Need {
    /// `layout` is that of the objects of SDCC. The error is about what the program says of itself.
    pub fn of(elf: &Elf, names: &Names, profile: &Profile, layout: &Layout) -> Result<Need, String> {
        let machine = Machine {
            code: &elf.code,
            registers: profile.iram.registers.span(),
            priority_registers: profile.priority_registers(),
        };
        let mut labels = machine.labels(&elf.address_taken);
        // Assembly can have a table of functions.
        labels.retain(|label| !names.has(*label));
        let mut records = calls::read(elf, &labels)?;
        for (Address(at), bytes) in &profile.stack.outside {
            if machine.byte(*at).is_ok() {
                return Err(format!(
                    "[stack.outside] {at:#06x} is within the program, in {}: the linker computes what that needs",
                    names.at(*at)
                ));
            }
            records.outside.insert(*at, *bytes);
        }
        let search = |detours| {
            let mut search = Search::new(machine, elf.entry, &records);
            search.detours = detours;
            // Without either nothing can go wrong between contexts.
            search.layout = Some(layout).filter(|layout| !layout.is_empty() || !records.switches.is_empty());
            search
        };
        let mut finder = search(BTreeSet::new());
        let chain = |links: Vec<Link>| Chain::new(&links, names);
        let open = |unknown| explain(&unknown, names);
        let detours = script::handlers(elf).map(|(number, vector)| {
            finder.find_detours(vector).map_err(|unknown| format!("interrupt {number}: {}", open(unknown)))
        });
        let detours = detours.collect::<Result<Vec<_>, _>>();
        let pairs = detours.iter().flatten().flatten().copied().collect::<BTreeSet<_>>();
        // What a search has found depends on the detours.
        let mut search = if pairs.is_empty() { finder } else { search(pairs) };

        let mut contexts = BTreeMap::from([(Context::Program, search.program().map(chain).map_err(open))]);
        for (name, entry) in &records.tasks {
            let mut task = search.task(*entry).map(chain).map_err(open);
            if task.as_ref().is_ok_and(|chain| chain.bytes() < ADDRESS) {
                task = Ok(Chain(vec![(names.at(*entry).into(), ADDRESS)]));
            }
            contexts.insert(Context::Task(name.clone()), task);
        }

        let handlers = || {
            detours?;
            let (mut chains, mut called, mut lets_in) = (Vec::new(), BTreeSet::new(), Vec::new());
            let mut handler = |name: String, entry| {
                let links = search.function(entry).map_err(|unknown| format!("{name}: {}", open(unknown)))?;
                lets_in.extend(search.lets_in(entry));
                Ok::<_, String>((name, chain(links), search.interrupts(entry)))
            };
            for (number, vector) in script::handlers(elf) {
                let (name, chain, interrupts) = handler(format!("interrupt {number}"), vector)?;
                chains.push((name, chain));
                called.extend(interrupts);
            }
            let in_image = chains.len();
            for (name, entry) in records.interrupts.iter().filter(|(_, entry)| !called.contains(entry)) {
                let (name, mut chain, _) = handler(format!("interrupt {name}"), *entry)?;
                chain.0.insert(0, ("the entry outside of the image, without what it saves".into(), ADDRESS));
                chains.push((name, chain));
            }
            // One handler interrupts another of a lower priority, and any that has let others in.
            let runs_alone = chains.len() == in_image && profile.starts_at_reset() && profile.stack.outside.is_empty();
            let is_followed = !search.has_lost_switch && contexts.values().all(Result::is_ok);
            let (mut at_once, mut reason) = priorities(profile, search.sets_priority, names, runs_alone, is_followed);
            at_once += lets_in.len();
            let places = lets_in.iter().map(|at| format!("{} lets others in at {at:#06x}", names.at(*at)));
            let lets_in = Some(places.collect::<Vec<_>>().join(" and ")).filter(|places| !places.is_empty());
            if let Some(places) = &lets_in {
                reason += &format!(", but {places}");
            }
            Ok(Handlers { chains, at_once, reason, lets_in })
        };
        let handlers = handlers();
        let locals = records.locals.iter().map(|(at, bytes, why)| Locals {
            function: names.at(*at).into(),
            bytes: *bytes,
            why: why.clone(),
        });
        let mut locals = locals.collect::<Vec<_>>();
        locals.sort_by_key(|locals| Reverse(locals.bytes));
        let mut need = Need { contexts, handlers, locals, conflicts: Vec::new(), warnings: Vec::new(), unshared: None };
        if let Some(layout) = search.layout {
            (need.conflicts, need.warnings, need.unshared) = conflicts(&mut search, layout, elf, names, profile, &need);
        }
        Ok(need)
    }

    /// Why nobody can tell what else uses the bytes that objects share.
    fn hidden(&self) -> Option<String> {
        if let Some((context, _)) = self.contexts.iter().find(|(_, chain)| chain.is_err()) {
            return Some(format!("it is not known what the {context} calls"));
        }
        match &self.handlers {
            Ok(handlers) => handlers.lets_in.clone(),
            Err(_) => Some("it is not known what the handlers of interrupts call".into()),
        }
    }

    /// Each context with the bytes that its stack needs, those of the handlers that can run at once included.
    pub fn stacks(&self) -> impl Iterator<Item = (&Context, Result<u32, &str>)> {
        self.contexts.iter().map(|(context, chain)| {
            let bytes = chain.as_ref().and_then(|chain| Ok(u32::from(chain.bytes()) + self.handlers.as_ref()?.bytes()));
            (context, bytes.map_err(String::as_str))
        })
    }

    /// The deepest chains of calls, a line for each function: those of the contexts that `show` selects, and of the
    /// handlers.
    pub fn chains(&self, show: impl Fn(&Context) -> bool) -> String {
        let mut out = String::new();
        let mut write = |what: &dyn fmt::Display, chain: &Chain| {
            writeln!(out, "{:5}  {what}", chain.bytes()).unwrap();
            for (name, bytes) in chain.0.iter().filter(|(_, bytes)| *bytes > 0) {
                writeln!(out, "{bytes:9}  {name}").unwrap();
            }
        };
        for (context, chain) in self.contexts.iter().filter(|(context, _)| show(context)) {
            if let Ok(chain) = chain {
                write(context, chain);
            }
        }
        if let Ok(Handlers { chains, at_once, reason, .. }) = &self.handlers {
            chains.iter().for_each(|(name, chain)| write(name, chain));
            if chains.len() > *at_once {
                let number = if *at_once == 1 { String::new() } else { format!("{at_once} ") };
                writeln!(out, "handlers that count: the {number}deepest, {reason}").unwrap();
            }
        }
        out
    }

    /// The functions whose locals the compiler could not give a fixed place, a line for each, the largest first.
    pub fn locals(&self) -> String {
        let line = |Locals { function, bytes, why }: &Locals| {
            format!("locals on the stack: {bytes:3}  {function}, as {why}\n")
        };
        self.locals.iter().map(line).collect()
    }
}

/// How many priorities the interrupts can have, and why. All have the same after a reset. More than one counts unless
/// it is certain that nothing changes that.
fn priorities(
    profile: &Profile,
    sets_priority: Option<u16>,
    names: &Names,
    runs_alone: bool,
    is_followed: bool,
) -> (usize, String) {
    let all = usize::from(profile.interrupts.priorities);
    let reason = match sets_priority {
        _ if all == 1 => return (1, "as the chip has one priority".into()),
        Some(at) => format!("{} sets priorities at {at:#06x}", names.at(at)),
        None if profile.priority_registers().is_empty() => {
            "the profile does not say which registers set priorities".into()
        }
        None if !runs_alone => "code outside of the image may have set priorities".into(),
        None if !is_followed => "the program goes where the linker cannot follow it".into(),
        None => return (1, "as the program sets no priority".into()),
    };
    (all, format!("one for each priority, as {reason}"))
}

/// What goes wrong between contexts, what may do so unseen, and why objects cannot share bytes. `need` has the rest.
fn conflicts(
    search: &mut Search,
    layout: &Layout,
    elf: &Elf,
    names: &Names,
    profile: &Profile,
    need: &Need,
) -> (Vec<String>, Vec<String>, Option<Reason>) {
    let tasks = need.contexts.iter().map(|(context, chain)| conflicts::Context {
        name: context.to_string(),
        entry: if let Context::Task(name) = context { search.records.tasks[name] } else { elf.entry },
        is_handler: false,
        unknown: chain.as_ref().err().cloned(),
    });
    let mut contexts = tasks.collect::<Vec<_>>();
    let mut handler = |search: &mut Search, name, entry| {
        let unknown = search.function(entry).err().map(|unknown| explain(&unknown, names));
        contexts.push(conflicts::Context { name, entry, is_handler: true, unknown });
    };
    let mut called = BTreeSet::new();
    for (number, vector) in script::handlers(elf) {
        // The search for the depth ends at the first handler that is not clear.
        handler(search, format!("interrupt {number}"), vector);
        called.extend(search.interrupts(vector));
    }
    for (name, entry) in search.records.interrupts.iter().filter(|(_, entry)| !called.contains(entry)) {
        handler(search, format!("interrupt {name}"), *entry);
    }
    let warnings = contexts.iter().filter_map(|context| {
        let unknown = context.unknown.as_ref()?;
        let dangers = [
            (context.is_handler && !search.records.switches.is_empty(), "switches to another task"),
            (contexts.len() > 1 && !layout.is_empty(), "calls functions of C that another context runs too"),
        ];
        let dangers = dangers.iter().filter(|(exists, _)| *exists).map(|(_, what)| *what).collect::<Vec<_>>();
        let the = if context.is_handler { "" } else { "the " };
        let what = format!("nothing checks if {the}{} {}", context.name, dangers.join(" or "));
        (!dangers.is_empty()).then(|| format!("{what}, as the linker cannot follow it: {unknown}"))
    });
    let warnings = warnings.collect();
    let protected = profile.interrupts.protected.iter().flat_map(|name| names.find(name)).collect();
    let nests = need.handlers.as_ref().map_or(true, |handlers| handlers.at_once > 1);
    let all = Contexts::new(search, layout, &protected, names);
    let (problems, avoidable) = all.problems(&contexts, nests, names);
    let Some(shared) = &layout.shared else { return (problems, warnings, None) };
    let reason = |cure| move |why| Reason { why, cure };
    let unshared = need.hidden().map(reason(FOLLOW)).or(avoidable.map(reason(KEEP_APART))).or_else(|| {
        let loss = sharing::loss(search, layout, &contexts)?;
        Some(reason(NO_OVERLAY)(all.loss(loss, shared, names)))
    });
    (problems, warnings, unshared)
}

const FOLLOW: &str = "The linker must be able to follow all calls for that";
const KEEP_APART: &str = "Compile one of these functions as __reentrant or with #pragma nooverlay, or call it only in \
                          critical sections and add it to [interrupts] protected in mcs51.toml";
const NO_OVERLAY: &str = "Use #pragma nooverlay for functions of C with assembly that calls others, and put the variables \
                          of other assembly into DSEG";

fn explain(unknown: &Unknown, names: &Names) -> String {
    let at = unknown.at;
    let path = unknown.path.iter().map(|function| names.at(*function)).collect::<Vec<_>>();
    let name = names.at(at);
    let reason = match unknown.why {
        Why::Recursion => return format!("a function calls itself: {}", path.join(" -> ")),
        Why::Guess => {
            return format!(
                "a function calls itself: {}. It does if the call through a pointer at {at:#06x} in {name} goes there. \
                 Nothing says where a call in an object of SDCC goes, so it can be each function whose address the program \
                 takes",
                path.join(" -> ")
            );
        }
        Why::NoProgram => format!(
            "the program goes to {at:#06x}, where the image has nothing. If there is a function, in a ROM for example, \
             [stack.outside] in mcs51.toml can say what it needs"
        ),
        Why::NoInstruction => format!("the byte at {at:#06x} in {name} is no instruction"),
        Why::StackPointer => {
            format!("{name} sets the stack pointer at {at:#06x} to a value that the code does not show")
        }
        Why::Growth => format!(
            "{name} has more than 255 bytes on the stack at {at:#06x}, or pushes in a loop whose end the code does not \
             show"
        ),
        Why::Return => format!("{name} returns at {at:#06x} to an address that no call has put on the stack"),
        Why::Jump => format!("nothing says where the jmp @a+dptr at {at:#06x} in {name} goes"),
        Why::NoFunction => {
            format!("{name} calls a function through a pointer, but the program takes the address of none that fits")
        }
        Why::Patience => format!("{name} is too complex to follow"),
    };
    format!("{reason} (calls: {})", path.join(" -> "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elf::{Chunk, Section};
    use crate::sdcc::{Memory, Part};

    const MAP: &str = "
       0        0        3     1 CODE                 startup.o:(.mcs51.start.stack)
       3        3        3     1 CODE                 app.o:(.text.main)
       3        3        5     1 CODE                         app::main
      10       10        5     1 CODE                 app.o:(.text.f)
      10       10        5     1 CODE                         app::f
      20       20        1     1 CODE                 app.o:(.text.tick)
      20       20        1     1 CODE                         app::tick
      30       30        5     1 CODE                 app.o:(.text.rx)
      30       30        5     1 CODE                         app::rx
      40       40        5     1 CODE                 app.o:(.text.blink)
      40       40        5     1 CODE                         app::blink
      50       50        5     1 CODE                 app.o:(.text.swap)
      50       50        5     1 CODE                         swap
      60       60        5     1 CODE                 app.o:(.text.enter)
      60       60        5     1 CODE                         enter
      70       70        8     1 CODE                 app.o:(.text.nested)
      70       70        8     1 CODE                         app::nested
";

    /// A program that calls `f`, which pushes a byte, with these handlers by number.
    fn need(f: &[u8], handlers: &[(u8, u32)]) -> Need {
        need_on("", f, handlers, &[])
    }

    fn need_on(profile: &str, f: &[u8], handlers: &[(u8, u32)], records: &[(u8, &str)]) -> Need {
        need_with(&[0x8f, 0x81, 0x22], profile, f, handlers, records) // mov sp, r7; ret
    }

    fn need_with(swap: &[u8], profile: &str, f: &[u8], handlers: &[(u8, u32)], records: &[(u8, &str)]) -> Need {
        need_or_error(swap, profile, f, handlers, records).unwrap()
    }

    fn need_or_error(
        swap: &[u8],
        profile: &str,
        f: &[u8],
        handlers: &[(u8, u32)],
        records: &[(u8, &str)],
    ) -> Result<Need, String> {
        let chunk = |address, bytes: &[u8]| Chunk { address, bytes: bytes.to_vec() };
        let code = vec![
            chunk(0x00, &[0x75, 0x81, 0x47]),             // mov sp, #47
            chunk(0x03, &[0x12, 0x00, 0x10, 0x80, 0xfe]), // lcall 10; sjmp .
            chunk(0x10, f),
            chunk(0x20, &[0x32]),                         // reti
            chunk(0x30, &[0xc0, 0xe0, 0xd0, 0xe0, 0x32]), // push acc; pop acc; reti
            chunk(0x40, &[0x12, 0x00, 0x50, 0x80, 0xfb]), // lcall 50; sjmp 40
            chunk(0x50, swap),
            chunk(0x60, &[0x12, 0x00, 0x20, 0x32]), // lcall 20; reti
            chunk(0x70, &[0x12, 0x00, 0x14, 0xc0, 0xe0, 0xd0, 0xe0, 0x32]), // lcall 14; push acc; pop acc; reti
        ];
        let section = |&(number, address)| Section { name: format!(".vector.{number}"), address, size: 3 };
        let sections = handlers.iter().map(section).collect();
        let calls =
            records.iter().flat_map(|(address, text)| [&[*address, 0], text.as_bytes(), &[0]].concat()).collect();
        let elf = Elf { code, sections, calls, ..Elf::default() };
        Need::of(&elf, &Names::parse(MAP), &Profile::parse(profile).unwrap(), &Layout::default())
    }

    /// The bytes for each context, by its name.
    fn bytes(need: &Need) -> Vec<(String, Result<u32, &str>)> {
        need.stacks().map(|(context, bytes)| (context.to_string(), bytes)).collect()
    }

    fn program(need: &Need) -> Result<u32, &str> {
        need.stacks().next().unwrap().1
    }

    #[test]
    fn contexts_that_share_a_function_of_c() {
        let map = "
      10       10        5     1 CODE                 0-c.o:(.text.c.CSEG)
      10       10        5     1 CODE                         _add
      20       20        4     1 CODE                 app.o:(.text.tick)
      20       20        4     1 CODE                         tick
";
        let chunk = |address, bytes: &[u8]| Chunk { address, bytes: bytes.to_vec() };
        let elf = Elf {
            code: vec![
                chunk(0x00, &[0x12, 0x00, 0x10, 0x80, 0xfe]), // lcall 10; sjmp .
                chunk(0x10, &[0x8f, 0x50, 0xe5, 0x50, 0x22]), // mov 50, r7; mov a, 50; ret
                chunk(0x20, &[0x12, 0x00, 0x10, 0x32]),       // lcall 10; reti
            ],
            sections: vec![Section { name: ".vector.1".into(), address: 0x20, size: 3 }],
            ..Elf::default()
        };
        let part = |mark: &str, memory, size| Part {
            section: String::new(),
            mark: mark.into(),
            memory,
            size,
            is_overlay: false,
            symbols: Vec::new(),
            variables: Vec::new(),
            outside: Vec::new(),
        };
        let mut layout = Layout::default();
        let parts = [part("code", Memory::Code, 5), part("data", Memory::Data, 1)];
        layout.add("c.rel", true, &parts, |mark| Some(if mark == "code" { 0x10 } else { 0x50 }));
        let conflicts = |profile: &str| {
            Need::of(&elf, &Names::parse(map), &Profile::parse(profile).unwrap(), &layout).unwrap().conflicts
        };
        let [conflict] = &conflicts("")[..] else { panic!("{:?}", conflicts("")) };
        assert!(conflict.starts_with("two contexts can run _add at the same time"), "{conflict}");
        assert!(conflict.contains("\n  interrupt 1: tick -> _add\n"), "{conflict}");
        assert_eq!(conflicts("[interrupts]\nprotected = ['_add']"), <[&str; 0]>::default());
    }

    #[test]
    fn why_objects_cannot_share_bytes() {
        let map = "
      10       10        5     1 CODE                 0-a.o:(.text.a.CSEG)
      10       10        5     1 CODE                         _a
      18       18        5     1 CODE                 1-b.o:(.text.b.CSEG)
      18       18        5     1 CODE                         _b
      20       20        8     1 CODE                 app.o:(.text.tick)
      20       20        8     1 CODE                         tick
";
        let part = |mark: &str, memory| Part {
            section: String::new(),
            mark: mark.into(),
            memory,
            size: 5,
            is_overlay: memory == Memory::Data,
            symbols: Vec::new(),
            variables: vec![(1, 1, 0), (3, 1, 0)].into_iter().filter(|_| memory == Memory::Code).collect(),
            outside: Vec::new(),
        };
        let mut layout = Layout::new(Some(crate::profile::Span::new(0x50, 0x55)));
        for (name, start) in [("a.rel", 0x10), ("b.rel", 0x18)] {
            let parts = [part("code", Memory::Code), part("shared", Memory::Data)];
            layout.add(name, true, &parts, |mark| Some(if mark == "code" { start } else { 0x50 }));
        }
        // The program calls _a and goes on with `rest`. The handler is at 20.
        let need = |profile: &str, rest: &[u8], handler: &[u8]| {
            let chunk = |address, bytes: &[u8]| Chunk { address, bytes: bytes.to_vec() };
            let elf = Elf {
                code: vec![
                    chunk(0x00, &[&[0x12, 0x00, 0x10], rest, &[0x80, 0xfe]].concat()),
                    chunk(0x10, &[0x8f, 0x50, 0xe5, 0x50, 0x22]), // mov 50, r7; mov a, 50; ret
                    chunk(0x18, &[0x8f, 0x50, 0xe5, 0x50, 0x22]),
                    chunk(0x20, handler),
                ],
                sections: vec![Section { name: ".vector.1".into(), address: 0x20, size: 3 }],
                ..Elf::default()
            };
            Need::of(&elf, &Names::parse(map), &Profile::parse(profile).unwrap(), &layout).unwrap()
        };
        let why = |profile: &str, rest: &[u8], handler: &[u8]| need(profile, rest, handler).unshared.map(|r| r.why);
        const CALLS_B: [u8; 4] = [0x12, 0x00, 0x18, 0x32]; // lcall 18; reti
        assert_eq!(why("", &[], &[0x32]), None);
        assert_eq!(
            why("", &[], &CALLS_B).unwrap(),
            "two contexts can run _a and _b at the same time\n  program: ? -> _a\n  interrupt 1: tick -> _b"
        );
        assert_eq!(why("[interrupts]\nprotected = ['_a']", &[], &CALLS_B), None);
        // clr a; jmp @a+dptr
        assert_eq!(why("", &[0xe4, 0x73], &[0x32]).unwrap(), "it is not known what the program calls");
        assert_eq!(why("", &[], &[0xe4, 0x73]).unwrap(), "it is not known what the handlers of interrupts call");
        for (rest, handler, name) in
            [(&[0xe4, 0x73][..], &[0x32][..], "the program"), (&[], &[0xe4, 0x73], "interrupt 1")]
        {
            let [warning] = &need("", rest, handler).warnings[..] else { panic!("{name}") };
            let what = "calls functions of C that another context runs too, as the linker cannot follow it";
            assert!(warning.starts_with(&format!("nothing checks if {name} {what}: ")), "{warning}");
        }
        // The next interrupt can come before the end of the handler: lcall 24; reti; 24: reti
        assert_eq!(why("", &[], &[0x12, 0x00, 0x24, 0x32, 0x32]).unwrap(), "tick lets others in at 0x0020");
    }

    const PUSHES: [u8; 5] = [0xc0, 0xe0, 0xd0, 0xe0, 0x22];
    const TASK: [(u8, &str); 2] = [(0x40, "task blink"), (0x50, "switch 2")];

    #[test]
    fn the_handlers_count_on_top_of_the_program() {
        assert_eq!(program(&need(&PUSHES, &[])), Ok(3));
        assert_eq!(program(&need(&PUSHES, &[(0, 0x20)])), Ok(3 + 2));
        let need = need(&PUSHES, &[(0, 0x20), (1, 0x30), (5, 0x30)]);
        assert_eq!(program(&need), Ok(3 + 3));
        assert_eq!(
            need.chains(|_| true),
            "    3  program\n        3  app::f\n    2  interrupt 0\n        2  app::tick\n    3  interrupt 1\n        \
             3  app::rx\n    3  interrupt 5\n        3  app::rx\nhandlers that count: the deepest, as the program \
             sets no priority\n"
        );
    }

    /// `f`, which sets the priority register of the 8052 and pushes a byte.
    const SETS_PRIORITY: [u8; 8] = [0x75, 0xb8, 0x02, 0xc0, 0xe0, 0xd0, 0xe0, 0x22];

    #[test]
    fn one_handler_of_each_priority_counts() {
        let handlers = [(0, 0x20), (1, 0x30), (5, 0x30)];
        let need = |profile: &str| need_on(&format!("[interrupts]\n{profile}"), &SETS_PRIORITY, &handlers, &[]);
        let bytes = |profile| program(&need(profile)).unwrap();
        assert_eq!(bytes("priorities = 1"), 3 + 3);
        assert_eq!(bytes(""), 3 + 3 + 3);
        assert_eq!(bytes("priorities = 4"), 3 + 3 + 3 + 2);
        let last = |profile| need(profile).chains(|_| true).lines().last().unwrap().to_string();
        assert_eq!(last("priorities = 1"), "handlers that count: the deepest, as the chip has one priority");
        assert_eq!(
            last(""),
            "handlers that count: the 2 deepest, one for each priority, as app::f sets priorities at 0x0010"
        );
    }

    #[test]
    fn a_priority_that_may_be_set_elsewhere_counts() {
        let handlers = [(0, 0x20), (1, 0x30), (3, 0x20), (5, 0x20)];
        let last = |need: Need| {
            let bytes = need.stacks().next().unwrap().1.unwrap_or(0);
            (bytes, need.chains(|_| true).lines().last().unwrap().split_once(", as ").unwrap().1.to_string())
        };
        let on = |profile| last(need_on(profile, &PUSHES, &handlers, &[]));
        assert_eq!(on(""), (3 + 3, "the program sets no priority".into()));
        let registers = "the profile does not say which registers set priorities";
        assert_eq!(on("[interrupts]\npriorities = 3"), (3 + 3 + 2 + 2, registers.into()));
        assert_eq!(on("[interrupts]\npriorities = 3\npriority_registers = [0xb8]"), on(""));
        assert_eq!(on("[interrupts]\npriority_registers = []"), (3 + 3 + 2, registers.into()));
        let outside = "code outside of the image may have set priorities";
        assert_eq!(on("[startup]\nstack = false"), (3 + 3 + 2, outside.into()));
        // The entry of an interrupt that is not in the image.
        let foreign = need_on("", &PUSHES, &[(1, 0x30), (5, 0x30)], &[(0x20, "interrupt tick")]);
        assert_eq!(last(foreign), (3 + 4 + 3, outside.into()));
        // What a task does is only known if its depth is.
        let task = need_on("", &PUSHES, &handlers, &TASK[..1]);
        assert_eq!(last(task), (3 + 3 + 2, "the program goes where the linker cannot follow it".into()));
    }

    #[test]
    fn a_priority_can_be_set_by_code_that_only_a_task_runs() {
        let handlers = [(0, 0x20), (1, 0x30)];
        let bytes = |swap: &[u8], records: &[_]| program(&need_with(swap, "", &PUSHES, &handlers, records)).unwrap();
        let sets_priority = [0xd2, 0xb9, 0x22]; // setb b9; ret
        assert_eq!(bytes(&sets_priority, &[]), 3 + 3);
        assert_eq!(bytes(&sets_priority, &TASK[..1]), 3 + 3 + 2);
        // Nothing follows a switch, but its code counts up to the end.
        assert_eq!(bytes(&[0x8f, 0x81, 0x22], &TASK), 3 + 3);
        assert_eq!(bytes(&[0x8f, 0x81, 0xd2, 0xb9, 0x22], &TASK), 3 + 3 + 2);
    }

    #[test]
    fn a_handler_that_lets_others_in_counts_with_them() {
        // interrupt 0: lcall 14; push acc; pop acc; reti; and at 14 a reti that ends the handler for the processor.
        let f = [0x22, 0x00, 0x00, 0x00, 0x32];
        let need = need_on("", &f, &[(0, 0x70), (1, 0x30), (5, 0x20)], &[]);
        assert_eq!(program(&need), Ok(2 + 4 + 3));
        assert!(need.chains(|_| true).ends_with(
            "handlers that count: the 2 deepest, as the program sets no priority, but app::nested lets others in at \
             0x0070\n"
        ));
    }

    #[test]
    fn the_handlers_count_for_each_task_and_for_main() {
        let need = need_on("", &PUSHES, &[(0, 0x20), (1, 0x30)], &TASK);
        assert_eq!(bytes(&need), [("program".into(), Ok(3 + 3)), ("task blink".into(), Ok(2 + 3))]);
        assert_eq!(need.chains(|context| *context != Context::Program).lines().next(), Some("    2  task blink"));
        assert!(
            need.chains(|_| true).contains("    3  program\n        3  app::f\n    2  task blink\n        2  swap\n")
        );
    }

    #[test]
    fn a_task_has_room_for_the_address_where_it_begins() {
        // f never returns and calls nothing.
        let need = need_on("", &[0x80, 0xfe], &[(0, 0x20)], &[(0x10, "task idle")]);
        assert_eq!(bytes(&need)[1], ("task idle".into(), Ok(2 + 2)));
        assert!(need.chains(|_| true).contains("    2  task idle\n        2  app::f\n"));
    }

    #[test]
    fn an_interrupt_with_a_vector_in_the_image_counts_once() {
        let records = [(0x20, "interrupt tick")];
        // The vector goes to `enter`, which calls `tick`.
        assert_eq!(program(&need_on("", &PUSHES, &[(1, 0x60)], &records)), Ok(3 + 4));
        // Another vector does not. What calls `tick` is outside of the image, and an interrupt too.
        let need = need_on("", &PUSHES, &[(1, 0x30)], &records);
        assert_eq!(program(&need), Ok(3 + 3 + 4));
        assert!(need.chains(|_| true).contains(
            "    4  interrupt tick\n        2  the entry outside of the image, without what it saves\n        2  \
             app::tick\n"
        ));
    }

    #[test]
    fn a_handler_must_not_switch() {
        // At 11 a handler, which calls the function at 15. That one jumps to the switch.
        let long = [0x22, 0x12, 0x00, 0x15, 0x32, 0x02, 0x00, 0x50];
        // The same with acall, a nop and ajmp.
        let short = [0x22, 0x11, 0x15, 0x32, 0x00, 0x01, 0x50];
        let conflicts_in = |code: &[u8], profile: &str, handlers: &[_], records: &[_]| {
            need_on(profile, code, handlers, &[&TASK[..], records].concat()).conflicts
        };
        let conflicts = |profile: &str, handlers: &[_], records: &[_]| {
            let conflicts = conflicts_in(&long, profile, handlers, records);
            assert_eq!(conflicts_in(&short, profile, handlers, records), conflicts);
            conflicts
        };
        let none = <[&str; 0]>::default();
        assert_eq!(conflicts("", &[(1, 0x20)], &[]), none);
        for profile in ["", "[interrupts]\nprotected = ['app::f', 'swap']"] {
            let [problem] = &conflicts(profile, &[(1, 0x11), (2, 0x20)], &[])[..] else { panic!() };
            assert!(
                problem.starts_with("interrupt 1 switches to another task: app::f -> swap\nA handler"),
                "{problem}"
            );
        }
        let [problem] = &conflicts("", &[], &[(0x11, "interrupt rx")])[..] else { panic!() };
        assert!(problem.starts_with("interrupt rx switches to another task: "), "{problem}");
    }

    #[test]
    fn a_handler_that_nobody_can_follow_may_switch() {
        // At 11 a handler that jumps through DPTR.
        let warnings = |handlers: &[_], records: &[_]| need_on("", &[0x22, 0x73], handlers, records).warnings;
        let [warning] = &warnings(&[(1, 0x11), (2, 0x20)], &TASK)[..] else { panic!() };
        let reason = "nothing says where the jmp @a+dptr at 0x0011 in app::f goes (calls: app::f)";
        let what = "nothing checks if interrupt 1 switches to another task, as the linker cannot follow it";
        assert_eq!(*warning, format!("{what}: {reason}"));
        let none = <[&str; 0]>::default();
        assert_eq!(warnings(&[(2, 0x20)], &TASK), none);
        assert_eq!(warnings(&[(1, 0x11)], &[]), none);
        // There is no C that a task could share.
        assert_eq!(need_with(&[0x73], "", &PUSHES, &[], &[TASK[0], (0x60, "switch 2")]).warnings, none);
    }

    #[test]
    fn functions_outside_of_the_image() {
        const CALLS: [u8; 4] = [0x12, 0x44, 0x00, 0x22]; // lcall 4400; ret
        let outside = "[stack.outside]\n0x4400 = 7";
        assert_eq!(program(&need_on(outside, &CALLS, &[], &[])), Ok(2 + 2 + 7));
        // Such a function can set priorities.
        let two = [(1, 0x20), (2, 0x30)];
        assert_eq!(program(&need_on(outside, &CALLS, &two, &[])), Ok(2 + 2 + 7 + 3 + 2));
        let one = format!("[interrupts]\npriorities = 1\n{outside}");
        assert_eq!(program(&need_on(&one, &CALLS, &two, &[])), Ok(2 + 2 + 7 + 3));
        // Another one is an error as before.
        assert!(program(&need_on("[stack.outside]\n0x4401 = 7", &CALLS, &[], &[])).is_err());

        for at in ["0x0010", "0x0013"] {
            let error = need_or_error(&[], &format!("[stack.outside]\n{at} = 7"), &CALLS, &[], &[]).err().unwrap();
            assert!(error.contains(&format!("{at} is within the program, in app::f")), "{error}");
        }
    }

    #[test]
    fn a_program_without_a_known_depth_says_why() {
        for (f, reason) in [
            (&[0x12, 0x00, 0x10, 0x22][..], "a function calls itself: app::f -> app::f"),
            (
                &[0x02, 0x44, 0x00],
                "the program goes to 0x4400, where the image has nothing. If there is a function, in a ROM for example, \
                 [stack.outside] in mcs51.toml can say what it needs (calls: .mcs51.start.stack -> app::f)",
            ),
            (
                &[0x73],
                "nothing says where the jmp @a+dptr at 0x0010 in app::f goes (calls: .mcs51.start.stack -> app::f)",
            ),
        ] {
            assert_eq!(program(&need(f, &[])), Err(reason));
            // That says nothing about a task.
            let need = need_on("", f, &[(0, 0x20)], &TASK);
            assert_eq!(bytes(&need), [("program".into(), Err(reason)), ("task blink".into(), Ok(2 + 2))]);
        }
        // push acc; sjmp: the same function as a handler. It can come on every stack.
        let need = need_on("", &[0x22, 0xc0, 0xe0, 0x80, 0xfc], &[(3, 0x11)], &TASK);
        for (_, bytes) in need.stacks() {
            let error = bytes.unwrap_err();
            assert!(error.starts_with("interrupt 3: app::f has more than 255 bytes on the stack at 0x0011"), "{error}");
        }
    }

    #[test]
    fn a_task_without_a_known_depth_says_why() {
        // Without its record nobody knows what `swap` does.
        let need = need_on("", &PUSHES, &[], &TASK[..1]);
        let reason =
            "swap sets the stack pointer at 0x0050 to a value that the code does not show (calls: app::blink -> swap)";
        assert_eq!(bytes(&need), [("program".into(), Ok(3)), ("task blink".into(), Err(reason))]);
    }
}
