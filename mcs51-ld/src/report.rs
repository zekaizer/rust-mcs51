//! How much memory a program takes.

use std::fmt::Write;

use crate::elf::Elf;
use crate::profile::{Profile, Span};
use crate::script::{self, BSS, DATA, IRAM, LOCALS};

pub struct Usage {
    program: u32,
    initial_values: u32,
    statics: u32,
    locals: u32,
    variables: u32,
    /// None if whoever starts the image sets the stack pointer.
    stack: Option<Span>,
}

/// R0 to R7.
const BANK: u32 = 8;

impl Usage {
    pub fn of(elf: &Elf, profile: &Profile) -> Usage {
        let sum = |part: &str| elf.sections.iter().filter(|s| s.name.starts_with(part)).map(|s| s.size).sum::<u32>();
        let code = elf.code.iter().map(|c| c.bytes.len() as u32).sum::<u32>();
        Usage {
            program: code - sum(DATA),
            initial_values: sum(DATA),
            statics: sum(DATA) + sum(BSS),
            locals: sum(LOCALS),
            variables: sum(IRAM),
            stack: profile.startup.stack.then(|| script::stack(profile, elf)),
        }
    }

    fn totals(&self, profile: &Profile) -> [(&'static str, u32, u32, Option<u32>); 3] {
        let size = |ranges: &[Span]| ranges.iter().map(|r| r.end - r.start).sum::<u32>();
        [
            ("CODE", self.program + self.initial_values, size(&profile.code.ranges), profile.budget.code),
            ("XDATA", self.statics + self.locals, size(&profile.xdata.ranges), profile.budget.xdata),
            ("IRAM", BANK + profile.iram.registers.count() + self.variables, profile.iram.size(), profile.budget.iram),
        ]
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
        let registers = profile.iram.registers.count();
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
        match self.stack {
            Some(stack) => writeln!(
                out,
                "stack: {} bytes, {:#04x} to {:#04x}",
                stack.end - stack.start,
                stack.start,
                stack.end - 1
            ),
            None => writeln!(out, "stack: set by whoever starts the image"),
        }
        .unwrap();
        out
    }
}
