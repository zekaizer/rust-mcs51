//! How much memory a program takes.

use std::fmt::Write;

use crate::elf::Elf;
use crate::profile::{Profile, Span};
use crate::script::{self, BSS, DATA, IRAM, IRAM_DATA, LOCALS};
use crate::stack::{Context, Need};

pub struct Usage {
    program: u32,
    initial_values: u32,
    statics: u32,
    locals: u32,
    variables: u32,
    /// `None` if only whoever starts the image knows the place.
    stack: Option<Span>,
    stack_need: Need,
}

fn internal(Span { start, end }: Span) -> String {
    if start == end {
        return "0 bytes".into();
    }
    format!("{} bytes, {start:#04x} to {:#04x}", end - start, end - 1)
}

/// R0 to R7.
const BANK: u32 = 8;

impl Usage {
    pub fn of(elf: &Elf, profile: &Profile, stack_need: Need) -> Usage {
        let sum = |part: &str| elf.sections.iter().filter(|s| s.name.starts_with(part)).map(|s| s.size).sum::<u32>();
        let code = elf.code.iter().map(|c| c.bytes.len() as u32).sum::<u32>();
        let initial_values = sum(DATA) + sum(IRAM_DATA);
        Usage {
            program: code - initial_values,
            initial_values,
            statics: sum(DATA) + sum(BSS),
            locals: sum(LOCALS),
            variables: sum(IRAM),
            stack: script::stack(profile, elf),
            stack_need,
        }
    }

    fn totals(&self, profile: &Profile) -> [(&'static str, u32, u32, Option<u32>); 3] {
        let size = |ranges: &[Span]| ranges.iter().map(|r| r.end - r.start).sum::<u32>();
        [
            ("CODE", self.program + self.initial_values, size(&profile.code.ranges), profile.budget.code),
            ("XDATA", self.statics + self.locals, size(&profile.xdata()), profile.budget.xdata),
            (
                "IRAM",
                BANK + u32::from(profile.iram.registers.count) + self.variables,
                profile.iram.size(),
                profile.budget.iram,
            ),
        ]
    }

    /// Why the program may not fit in the stack.
    pub fn stack_problem(&self, profile: &Profile) -> Option<String> {
        let place = self.stack?;
        let (program, need) = self.stack_need.stacks().next()?;
        match need {
            Ok(bytes) if bytes > place.end - place.start => Some(format!(
                "the program needs {bytes} bytes of stack, but there are only {}\n{}",
                internal(place),
                self.stack_need.chains(|context| context == program).trim_end()
            )),
            Err(reason) if profile.stack.size.is_none() => Some(format!(
                "it is not known how much stack the program needs: {reason}\nIf you know it, say it with [stack] size in \
                 mcs51.toml: then so much must be left, and nothing checks if it is enough"
            )),
            _ => None,
        }
    }

    /// One message for each budget that the program exceeds.
    pub fn over_budget(&self, profile: &Profile) -> Vec<String> {
        let over = |(memory, used, _, budget): (&str, u32, u32, Option<u32>)| {
            let budget = budget.filter(|b| used > *b)?;
            Some(format!("the program takes {used} bytes of {memory}, {} more than its budget", used - budget))
        };
        self.totals(profile).into_iter().filter_map(over).collect()
    }

    pub fn text(&self, profile: &Profile) -> String {
        let registers = profile.iram.registers.count;
        let parts = [
            format!("program {}, initial values {}", self.program, self.initial_values),
            format!("statics {}, locals {}", self.statics, self.locals),
            format!("R0 to R7 {BANK}, virtual registers {registers}, variables {}", self.variables),
        ];
        let mut out = String::from("memory   used  budget  exists  bytes\n");
        for ((memory, used, exists, budget), parts) in self.totals(profile).into_iter().zip(parts) {
            let budget = budget.map_or("-".into(), |b| b.to_string());
            writeln!(out, "{memory:6} {used:6}  {budget:>6}  {exists:6}  {parts}").unwrap();
        }
        let place = self.stack.map_or("set by whoever starts the image".into(), internal);
        for (context, need) in self.stack_need.stacks() {
            let place = if *context == Context::Program { &place } else { "none" };
            match need {
                Ok(bytes) => writeln!(out, "stack: {place}; the {context} needs {bytes}"),
                Err(reason) => writeln!(out, "stack: {place}; it is not known how much the {context} needs: {reason}"),
            }
            .unwrap();
        }
        out + &self.stack_need.chains(|_| true)
    }
}
