//! How much memory a program takes.

use std::collections::BTreeMap;
use std::fmt::Write;

use crate::elf::Elf;
use crate::profile::{Profile, Span};
use crate::script::{self, BSS, DATA, IRAM, IRAM_DATA, LOCALS};
use crate::sdcc::{Objects, Places};
use crate::stack::{Context, Need, Reason};

/// The parameters and locals in `OSEG`, if several objects of SDCC have some.
pub struct Overlay {
    objects: usize,
    /// Bytes of all, and of the largest.
    all: u32,
    largest: u32,
    is_shared: bool,
    reason: Option<Reason>,
}

impl Overlay {
    /// `reason` says why the objects do not share these bytes, if there is more to it than the room.
    pub fn of(elf: &Elf, objects: &Objects, places: &Places, reason: Option<Reason>) -> Result<Overlay, String> {
        let parts = objects.shareable(elf)?;
        let sizes = parts.iter().map(|part| part.size);
        Ok(Overlay {
            objects: parts.len(),
            all: sizes.clone().sum(),
            largest: sizes.max().unwrap_or(0),
            is_shared: places.shared().is_some(),
            reason,
        })
    }

    /// The bytes that several objects share.
    fn shared(&self) -> u32 {
        if self.is_shared { self.largest } else { 0 }
    }

    fn text(&self) -> String {
        let Overlay { objects, all, largest, .. } = self;
        let why = self.reason.as_ref().map_or("then the variables do not fit", |reason| &reason.why);
        match self {
            Overlay { objects: 0 | 1, .. } => String::new(),
            Overlay { is_shared: true, .. } => {
                format!("OSEG: {largest} bytes, which {objects} objects share. Apart they would take {all}\n")
            }
            _ => format!("OSEG: {all} bytes for {objects} objects. They could share {largest}, but {why}\n"),
        }
    }

    /// For an error, if the internal RAM is too small.
    pub fn note(&self) -> String {
        let Some(Reason { why, cure }) = &self.reason else { return String::new() };
        format!("\nOSEG takes {} bytes instead of {}, because {why}\n{cure}", self.all, self.largest)
    }
}

pub struct Usage {
    program: u32,
    initial_values: u32,
    statics: u32,
    locals: u32,
    variables: u32,
    /// Register banks, bits and variables at fixed addresses, of objects that are not ours.
    reserved: u32,
    /// The places of the stacks, but not one that only whoever starts the image knows.
    stacks: BTreeMap<Context, Span>,
    need: Need,
    overlay: Overlay,
}

/// A range of internal RAM, for messages.
pub fn internal(Span { start, end }: Span) -> String {
    if start == end {
        return "0 bytes".into();
    }
    format!("{} bytes, {start:#04x} to {:#04x}", end - start, end - 1)
}

/// R0 to R7.
const BANK: u32 = 8;

impl Usage {
    pub fn of(elf: &Elf, profile: &Profile, need: Need, overlay: Overlay) -> Usage {
        let sum = |part: &str| elf.sections.iter().filter(|s| s.name.starts_with(part)).map(|s| s.size).sum::<u32>();
        let code = elf.code.iter().map(|c| c.bytes.len() as u32).sum::<u32>();
        let initial_values = sum(DATA) + sum(IRAM_DATA);
        let place = |context: &Context| Some((context.clone(), script::stack(profile, elf, context)?));
        Usage {
            program: code - initial_values,
            initial_values,
            statics: sum(DATA) + sum(BSS),
            locals: sum(LOCALS),
            variables: sum(IRAM) + overlay.shared(),
            reserved: profile.reserved.iter().map(|r| r.end - r.start).sum::<u32>() - overlay.shared(),
            stacks: need.stacks().filter_map(|(context, _)| place(context)).collect(),
            need,
            overlay,
        }
    }

    fn totals(&self, profile: &Profile) -> [(&'static str, u32, u32, Option<u32>); 3] {
        let size = |ranges: &[Span]| ranges.iter().map(|r| r.end - r.start).sum::<u32>();
        [
            ("CODE", self.program + self.initial_values, size(&profile.code.ranges), profile.budget.code),
            ("XDATA", self.statics + self.locals, size(&profile.xdata()), profile.budget.xdata),
            (
                "IRAM",
                BANK + u32::from(profile.iram.registers.count) + self.variables + self.reserved,
                profile.iram.size(),
                profile.budget.iram,
            ),
        ]
    }

    /// Why a stack may be too small, or not be where the profile wants it.
    pub fn stack_problems(&self, profile: &Profile) -> Vec<String> {
        let tasks = self.need.stacks().filter_map(|(context, _)| match context {
            Context::Program => None,
            Context::Task(name) => Some(name.as_str()),
        });
        let tasks = tasks.collect::<Vec<_>>();
        let has = if tasks.is_empty() { "no tasks".into() } else { format!("only these tasks: {}", tasks.join(", ")) };
        // It is a slip: the task that is meant has another name, and does not get the place.
        let unknown = profile.tasks.keys().filter(|name| !tasks.contains(&name.as_str()));
        let mut problems = unknown
            .map(|name| format!("the profile has [tasks.{name}], but the program has {has}"))
            .collect::<Vec<_>>();
        for (context, need) in self.need.stacks() {
            let Some(place) = self.stacks.get(context) else { continue };
            let (key, is_claimed) = match context {
                Context::Program => ("[stack]".into(), profile.stack.size.is_some()),
                Context::Task(name) => (format!("[tasks.{name}]"), profile.tasks.contains_key(name)),
            };
            match need {
                Ok(bytes) if bytes > place.end - place.start => problems.push(format!(
                    "the {context} needs {bytes} bytes of stack, but there are only {}{}\n{}{}",
                    internal(*place),
                    self.stacks_before(context, profile),
                    self.need.chains(|shown| shown == context).trim_end(),
                    self.overlay.note()
                )),
                Err(reason) if !is_claimed => problems.push(format!(
                    "it is not known how much stack the {context} needs: {reason}\nIf you know it, say it with {key} \
                     size in mcs51.toml: then so much must be left, and nothing checks if it is enough"
                )),
                _ => {}
            }
        }
        problems
    }

    /// What else takes room where the stack of `context` is.
    fn stacks_before(&self, context: &Context, profile: &Profile) -> String {
        if *context != Context::Program || profile.stack.range.is_some() {
            return String::new();
        }
        let bytes = |(context, place): (&Context, &Span)| match context {
            Context::Task(name) if profile.task_range(name).is_none() => {
                Some(format!("{name} {}", place.end - place.start))
            }
            _ => None,
        };
        let tasks = self.stacks.iter().filter_map(bytes).collect::<Vec<_>>();
        if tasks.is_empty() { String::new() } else { format!(", behind the stacks of the tasks: {}", tasks.join(", ")) }
    }

    /// One message for each budget that the program exceeds.
    pub fn over_budget(&self, profile: &Profile) -> Vec<String> {
        let over = |(memory, used, _, budget): (&str, u32, u32, Option<u32>)| {
            let budget = budget.filter(|b| used > *b)?;
            let note = if memory == "IRAM" { self.overlay.note() } else { String::new() };
            Some(format!("the program takes {used} bytes of {memory}, {} more than its budget{note}", used - budget))
        };
        self.totals(profile).into_iter().filter_map(over).collect()
    }

    pub fn text(&self, profile: &Profile) -> String {
        let registers = profile.iram.registers.count;
        let reserved =
            if self.reserved == 0 { String::new() } else { format!(", banks, bits, fixed {}", self.reserved) };
        let parts = [
            format!("program {}, initial values {}", self.program, self.initial_values),
            format!("statics {}, locals {}", self.statics, self.locals),
            format!("R0 to R7 {BANK}, virtual registers {registers}, variables {}{reserved}", self.variables),
        ];
        let mut out = String::from("memory   used  budget  exists  bytes\n");
        for ((memory, used, exists, budget), parts) in self.totals(profile).into_iter().zip(parts) {
            let budget = budget.map_or("-".into(), |b| b.to_string());
            writeln!(out, "{memory:6} {used:6}  {budget:>6}  {exists:6}  {parts}").unwrap();
        }
        out += &self.overlay.text();
        for (context, need) in self.need.stacks() {
            let place =
                self.stacks.get(context).map_or("set by whoever starts the image".into(), |place| internal(*place));
            match need {
                Ok(bytes) => writeln!(out, "stack: {place}; the {context} needs {bytes}"),
                Err(reason) => writeln!(out, "stack: {place}; it is not known how much the {context} needs: {reason}"),
            }
            .unwrap();
        }
        out + &self.need.chains(|_| true) + &self.need.locals()
    }
}
