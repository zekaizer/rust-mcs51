//! How much stack a linked program needs: main and each task, with the handlers of interrupts on top.
//!
//! The answer comes from the machine code of the image, so compiled code, the startup code, the runtime library and
//! assembly are all alike.

mod calls;
mod machine;
mod search;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write};

use crate::elf::Elf;
use crate::map::Names;
use crate::profile::Profile;
use crate::script;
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
}

/// The handlers of interrupts. They run on the stack that is in use when the interrupt comes.
struct Handlers {
    /// With their names.
    chains: Vec<(String, Chain)>,
    /// How many can run at once: each interrupts one of a lower priority.
    at_once: usize,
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
    /// The error is about what the program says of itself.
    pub fn of(elf: &Elf, names: &Names, profile: &Profile) -> Result<Need, String> {
        let records = calls::read(elf)?;
        let mut search = Search::new(&elf.code, elf.entry, profile.iram.registers.span(), &records);
        let chain = |links: Vec<Link>| Chain::new(&links, names);
        let open = |unknown| explain(&unknown, names);

        let mut contexts = BTreeMap::from([(Context::Program, search.program().map(chain).map_err(open))]);
        for (name, entry) in &records.tasks {
            let mut task = search.task(*entry).map(chain).map_err(open);
            if task.as_ref().is_ok_and(|chain| chain.bytes() < ADDRESS) {
                task = Ok(Chain(vec![(names.at(*entry).into(), ADDRESS)]));
            }
            contexts.insert(Context::Task(name.clone()), task);
        }

        let mut handlers = || {
            let (mut chains, mut called) = (Vec::new(), BTreeSet::new());
            let mut handler = |name: String, entry| {
                let links = search.function(entry).map_err(|unknown| format!("{name}: {}", open(unknown)))?;
                Ok::<_, String>((name, chain(links), search.interrupts(entry)))
            };
            for (number, vector) in script::handlers(elf) {
                let (name, chain, interrupts) = handler(format!("interrupt {number}"), vector)?;
                chains.push((name, chain));
                called.extend(interrupts);
            }
            for (name, entry) in records.interrupts.iter().filter(|(_, entry)| !called.contains(entry)) {
                let (name, mut chain, _) = handler(format!("interrupt {name}"), *entry)?;
                chain.0.insert(0, ("the entry outside of the image, without what it saves".into(), ADDRESS));
                chains.push((name, chain));
            }
            Ok(Handlers { chains, at_once: profile.interrupts.priorities.into() })
        };
        Ok(Need { handlers: handlers(), contexts })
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
        if let Ok(Handlers { chains, at_once }) = &self.handlers {
            chains.iter().for_each(|(name, chain)| write(name, chain));
            if chains.len() > *at_once {
                writeln!(out, "handlers that count: the {at_once} deepest, one for each priority").unwrap();
            }
        }
        out
    }
}

fn explain(unknown: &Unknown, names: &Names) -> String {
    let at = unknown.at;
    let path = unknown.path.iter().map(|function| names.at(*function)).collect::<Vec<_>>();
    let name = names.at(at);
    let reason = match unknown.why {
        Why::Recursion => return format!("a function calls itself: {}", path.join(" -> ")),
        Why::NoProgram => format!("the program goes to {at:#06x}, where the image has nothing"),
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
        Why::NoFunction => format!(
            "{name} calls a function through a pointer, but the program takes the address of none with this signature"
        ),
        Why::Patience => format!("{name} is too complex to follow"),
    };
    format!("{reason} (calls: {})", path.join(" -> "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elf::{Chunk, Section};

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
";

    /// A program that calls `f`, which pushes a byte, with these handlers by number.
    fn need(f: &[u8], handlers: &[(u8, u32)]) -> Need {
        need_on("", f, handlers, &[])
    }

    fn need_on(profile: &str, f: &[u8], handlers: &[(u8, u32)], records: &[(u8, &str)]) -> Need {
        let chunk = |address, bytes: &[u8]| Chunk { address, bytes: bytes.to_vec() };
        let code = vec![
            chunk(0x00, &[0x75, 0x81, 0x47]),             // mov sp, #47
            chunk(0x03, &[0x12, 0x00, 0x10, 0x80, 0xfe]), // lcall 10; sjmp .
            chunk(0x10, f),
            chunk(0x20, &[0x32]),                         // reti
            chunk(0x30, &[0xc0, 0xe0, 0xd0, 0xe0, 0x32]), // push acc; pop acc; reti
            chunk(0x40, &[0x12, 0x00, 0x50, 0x80, 0xfb]), // lcall 50; sjmp 40
            chunk(0x50, &[0x8f, 0x81, 0x22]),             // mov sp, r7; ret
            chunk(0x60, &[0x12, 0x00, 0x20, 0x32]),       // lcall 20; reti
        ];
        let section = |&(number, address)| Section { name: format!(".vector.{number}"), address, size: 3 };
        let sections = handlers.iter().map(section).collect();
        let calls =
            records.iter().flat_map(|(address, text)| [&[*address, 0], text.as_bytes(), &[0]].concat()).collect();
        let elf = Elf { code, sections, calls, ..Elf::default() };
        Need::of(&elf, &Names::parse(MAP), &Profile::parse(profile).unwrap()).unwrap()
    }

    /// The bytes for each context, by its name.
    fn bytes(need: &Need) -> Vec<(String, Result<u32, &str>)> {
        need.stacks().map(|(context, bytes)| (context.to_string(), bytes)).collect()
    }

    fn program(need: &Need) -> Result<u32, &str> {
        need.stacks().next().unwrap().1
    }

    const PUSHES: [u8; 5] = [0xc0, 0xe0, 0xd0, 0xe0, 0x22];
    const TASK: [(u8, &str); 2] = [(0x40, "task blink"), (0x50, "switch 2")];

    #[test]
    fn the_deepest_handlers_count_on_top_of_the_program() {
        assert_eq!(program(&need(&PUSHES, &[])), Ok(3));
        assert_eq!(program(&need(&PUSHES, &[(0, 0x20)])), Ok(3 + 2));
        let need = need(&PUSHES, &[(0, 0x20), (1, 0x30), (5, 0x30)]);
        assert_eq!(program(&need), Ok(3 + 3 + 3));
        assert_eq!(
            need.chains(|_| true),
            "    3  program\n        3  app::f\n    2  interrupt 0\n        2  app::tick\n    3  interrupt 1\n        \
             3  app::rx\n    3  interrupt 5\n        3  app::rx\nhandlers that count: the 2 deepest, one \
             for each priority\n"
        );
    }

    #[test]
    fn one_handler_of_each_priority_counts() {
        let handlers = [(0, 0x20), (1, 0x30), (5, 0x30)];
        let bytes = |profile| program(&need_on(profile, &PUSHES, &handlers, &[])).unwrap();
        assert_eq!(bytes("[interrupts]\npriorities = 1"), 3 + 3);
        assert_eq!(bytes("[interrupts]\npriorities = 2"), 3 + 3 + 3);
        assert_eq!(bytes("[interrupts]\npriorities = 4"), 3 + 3 + 3 + 2);
    }

    #[test]
    fn the_handlers_count_for_each_task_and_for_main() {
        let need = need_on("", &PUSHES, &[(0, 0x20), (1, 0x30)], &TASK);
        assert_eq!(bytes(&need), [("program".into(), Ok(3 + 5)), ("task blink".into(), Ok(2 + 5))]);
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
        assert!(need.chains(|_| true).ends_with(
            "    4  interrupt tick\n        2  the entry outside of the image, without what it saves\n        2  \
             app::tick\n"
        ));
    }

    #[test]
    fn a_program_without_a_known_depth_says_why() {
        for (f, reason) in [
            (&[0x12, 0x00, 0x10, 0x22][..], "a function calls itself: app::f -> app::f"),
            (
                &[0x02, 0x44, 0x00],
                "the program goes to 0x4400, where the image has nothing (calls: .mcs51.start.stack -> app::f)",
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
