//! How much of the stack a linked program needs.
//!
//! The answer comes from the machine code of the image, so compiled code, the startup code, the runtime library and
//! assembly are all alike.

mod calls;
mod machine;
mod names;
mod search;

use std::fmt::Write;

use crate::elf::Elf;
use crate::profile::Profile;
use crate::script;
pub use names::Names;
use search::{Link, Search, Unknown, Why};

/// The stack that the program and the handlers of its interrupts need.
pub struct Need {
    program: Chain,
    /// By number.
    handlers: Vec<(u8, Chain)>,
    /// How many handlers can run at once: each interrupts one of a lower priority.
    priorities: usize,
}

/// The deepest chain of calls: the functions and the bytes that each has on the stack.
struct Chain(Vec<(String, u16)>);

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

impl Need {
    /// The error says what the machine code leaves open.
    pub fn of(elf: &Elf, names: &Names, profile: &Profile) -> Result<Need, String> {
        let pointers = calls::pointers(elf).ok_or("the section .mcs51.calls is damaged")?;
        let mut search = Search::new(&elf.code, elf.entry, profile.iram.registers.span(), &pointers);
        let open = |unknown| explain(&unknown, names);
        let program = Chain::new(&search.program().map_err(open)?, names);
        let handlers = script::handlers(elf).map(|(number, vector)| {
            let links = search.function(vector).map_err(|unknown| format!("interrupt {number}: {}", open(unknown)))?;
            Ok((number, Chain::new(&links, names)))
        });
        let priorities = profile.interrupts.priorities.into();
        Ok(Need { program, handlers: handlers.collect::<Result<_, String>>()?, priorities })
    }

    /// Those of the program, and of the deepest handlers that can run at once.
    pub fn bytes(&self) -> u32 {
        let mut handlers = self.handlers.iter().map(|(_, chain)| u32::from(chain.bytes())).collect::<Vec<_>>();
        handlers.sort_unstable_by(|a, b| b.cmp(a));
        u32::from(self.program.bytes()) + handlers.iter().take(self.priorities).sum::<u32>()
    }

    /// The deepest chains of calls, a line for each function.
    pub fn chains(&self) -> String {
        let handlers = self.handlers.iter().map(|(number, chain)| (format!("interrupt {number}"), chain));
        let mut out = String::new();
        for (what, chain) in [("program".to_string(), &self.program)].into_iter().chain(handlers) {
            writeln!(out, "{:5}  {what}", chain.bytes()).unwrap();
            for (name, bytes) in chain.0.iter().filter(|(_, bytes)| *bytes > 0) {
                writeln!(out, "{bytes:9}  {name}").unwrap();
            }
        }
        if self.handlers.len() > self.priorities {
            writeln!(out, "handlers that count: the {} deepest, one for each priority", self.priorities).unwrap();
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
";

    /// A program that calls `f`, which pushes a byte, with these handlers by number.
    fn need(f: &[u8], handlers: &[(u8, u32)]) -> Result<Need, String> {
        need_on("", f, handlers)
    }

    fn need_on(profile: &str, f: &[u8], handlers: &[(u8, u32)]) -> Result<Need, String> {
        let chunk = |address, bytes: &[u8]| Chunk { address, bytes: bytes.to_vec() };
        let code = vec![
            chunk(0x00, &[0x75, 0x81, 0x47]),             // mov sp, #47
            chunk(0x03, &[0x12, 0x00, 0x10, 0x80, 0xfe]), // lcall 10; sjmp .
            chunk(0x10, f),
            chunk(0x20, &[0x32]),                         // reti
            chunk(0x30, &[0xc0, 0xe0, 0xd0, 0xe0, 0x32]), // push acc; pop acc; reti
        ];
        let section = |&(number, address)| Section { name: format!(".vector.{number}"), address, size: 3 };
        let elf = Elf { code, sections: handlers.iter().map(section).collect(), ..Elf::default() };
        Need::of(&elf, &Names::parse(MAP), &Profile::parse(profile).unwrap())
    }

    const PUSHES: [u8; 5] = [0xc0, 0xe0, 0xd0, 0xe0, 0x22];

    #[test]
    fn the_deepest_handlers_count_on_top_of_the_program() {
        assert_eq!(need(&PUSHES, &[]).unwrap().bytes(), 3);
        assert_eq!(need(&PUSHES, &[(0, 0x20)]).unwrap().bytes(), 3 + 2);
        let need = need(&PUSHES, &[(0, 0x20), (1, 0x30), (5, 0x30)]).unwrap();
        assert_eq!(need.bytes(), 3 + 3 + 3);
        assert_eq!(
            need.chains(),
            "    3  program\n        3  app::f\n    2  interrupt 0\n        2  app::tick\n    3  interrupt 1\n        \
             3  app::rx\n    3  interrupt 5\n        3  app::rx\nhandlers that count: the 2 deepest, one \
             for each priority\n"
        );
    }

    #[test]
    fn one_handler_of_each_priority_counts() {
        let handlers = [(0, 0x20), (1, 0x30), (5, 0x30)];
        let bytes = |profile| need_on(profile, &PUSHES, &handlers).unwrap().bytes();
        assert_eq!(bytes("[interrupts]\npriorities = 1"), 3 + 3);
        assert_eq!(bytes("[interrupts]\npriorities = 2"), 3 + 3 + 3);
        assert_eq!(bytes("[interrupts]\npriorities = 4"), 3 + 3 + 3 + 2);
    }

    #[test]
    fn a_program_without_a_known_depth_says_why() {
        for (f, reason) in [
            (&[0x12, 0x00, 0x10, 0x22][..], "a function calls itself: app::f -> app::f"),
            (
                &[0x02, 0x40, 0x00],
                "the program goes to 0x4000, where the image has nothing (calls: .mcs51.start.stack -> app::f)",
            ),
            (
                &[0x73],
                "nothing says where the jmp @a+dptr at 0x0010 in app::f goes (calls: .mcs51.start.stack -> app::f)",
            ),
        ] {
            assert_eq!(need(f, &[]).err().as_deref(), Some(reason));
        }
        // push acc; sjmp: the same function as a handler.
        let error = need(&[0x22, 0xc0, 0xe0, 0x80, 0xfc], &[(3, 0x11)]).err().unwrap();
        assert!(error.starts_with("interrupt 3: app::f has more than 255 bytes on the stack at 0x0011"), "{error}");
    }
}
