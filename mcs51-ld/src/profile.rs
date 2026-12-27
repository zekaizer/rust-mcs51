//! The profile of a chip, a file `mcs51.toml`. `default.toml` describes every key.

use std::collections::BTreeMap;
use std::fmt;

use serde::Deserialize;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Profile {
    pub ram: Ram,
    pub code: Code,
    pub xdata: Xdata,
    pub iram: Iram,
    pub stack: Stack,
    /// By name.
    pub tasks: BTreeMap<String, Task>,
    pub startup: Startup,
    pub interrupts: Interrupts,
    pub budget: Budget,
    /// Internal RAM that the linked objects need at places of their own. Not a key of the file.
    #[serde(skip)]
    pub reserved: Vec<Span>,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ram {
    Xdata,
    Idata,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Code {
    pub ranges: Vec<Span>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Xdata {
    ranges: Option<Vec<Span>>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Iram {
    size: u16,
    ranges: Option<Vec<Span>>,
    pub registers: Registers,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Registers {
    pub first: u8,
    pub count: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Stack {
    pub range: Option<Span>,
    pub size: Option<u8>,
    /// The bytes that each function outside of the image needs besides its return address.
    pub outside: BTreeMap<Address, u8>,
}

/// An address in CODE. TOML has only texts as keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(try_from = "String")]
pub struct Address(pub u16);

impl TryFrom<String> for Address {
    type Error = String;

    fn try_from(text: String) -> Result<Address, String> {
        let address = match text.strip_prefix("0x") {
            Some(digits) => u16::from_str_radix(digits, 16),
            None => text.parse(),
        };
        address.map(Address).map_err(|_| format!("{text:?} is not an address in CODE, such as \"0x1234\""))
    }
}

/// The stack of a task. A profile has one of the two keys.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Task {
    pub range: Option<Span>,
    pub size: Option<u8>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Startup {
    pub stack: bool,
    pub copy: bool,
    pub clear: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Interrupts {
    pub count: u8,
    first: Option<u16>,
    step: u16,
    pub priorities: u8,
    priority_registers: Option<Vec<u8>>,
    pub protected: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Budget {
    pub code: Option<u32>,
    pub xdata: Option<u32>,
    pub iram: Option<u32>,
}

/// Addresses that are next to each other. In a profile `[first, last]`; `end` is one more than the last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "[u16; 2]")]
pub struct Span {
    pub start: u32,
    pub end: u32,
}

impl Span {
    pub const fn new(start: u32, end: u32) -> Span {
        Span { start, end }
    }

    pub fn contains(&self, other: Span) -> bool {
        self.start <= other.start && other.end <= self.end
    }

    pub fn overlaps(&self, other: Span) -> bool {
        self.start < other.end && other.start < self.end
    }

    /// What is left without `hole`.
    pub fn without(self, hole: Span) -> impl Iterator<Item = Span> {
        let below = Span::new(self.start, self.end.min(hole.start));
        let above = Span::new(self.start.max(hole.end), self.end);
        [below, above].into_iter().filter(|s| s.start < s.end)
    }
}

impl TryFrom<[u16; 2]> for Span {
    type Error = String;

    fn try_from([first, last]: [u16; 2]) -> Result<Span, String> {
        if first > last {
            return Err(format!("the range [{first:#06x}, {last:#06x}] ends before it starts"));
        }
        Ok(Span::new(first.into(), u32::from(last) + 1))
    }
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:#06x} to {:#06x}", self.start, self.end - 1)
    }
}

impl Default for Profile {
    fn default() -> Profile {
        Profile {
            ram: Ram::Xdata,
            code: Code { ranges: vec![Span::new(0, 0x1_0000)] },
            xdata: Xdata::default(),
            iram: Iram::default(),
            stack: Stack::default(),
            tasks: BTreeMap::new(),
            startup: Startup::default(),
            interrupts: Interrupts::default(),
            budget: Budget::default(),
            reserved: Vec::new(),
        }
    }
}

impl Default for Iram {
    fn default() -> Iram {
        Iram { size: 256, ranges: None, registers: Registers { first: 0x30, count: 24 } }
    }
}

impl Default for Startup {
    fn default() -> Startup {
        Startup { stack: true, copy: true, clear: true }
    }
}

impl Default for Interrupts {
    fn default() -> Interrupts {
        Interrupts { count: 6, first: None, step: 8, priorities: 2, priority_registers: None, protected: Vec::new() }
    }
}

/// `startup.s` has code for this many ranges of each memory.
pub const MAX_RANGES: usize = 8;

/// Bytes of the jump at the start of CODE and of each interrupt vector.
pub const JUMP: u32 = 3;

impl Profile {
    /// Reads a profile and checks that its values fit together.
    pub fn parse(text: &str) -> Result<Profile, String> {
        let profile: Profile = toml::from_str(text).map_err(|e| e.to_string())?;
        profile.check()?;
        Ok(profile)
    }

    fn check(&self) -> Result<(), String> {
        ascending("code", &self.code.ranges)?;
        if self.code.ranges.is_empty() {
            return Err("[code] has no ranges".into());
        }

        let xdata = self.xdata();
        ascending("xdata", &xdata)?;
        if self.ram == Ram::Xdata && xdata.is_empty() {
            return Err(
                "ram = \"xdata\" needs at least one range in [xdata]; a chip without XDATA has ram = \"idata\"".into(),
            );
        }
        if xdata.len() > MAX_RANGES {
            return Err(format!("[xdata] has more than {MAX_RANGES} ranges"));
        }

        if !matches!(self.iram.size, 128 | 256) {
            return Err(format!("[iram] size = {}: an 8051 has 128 or 256 bytes", self.iram.size));
        }
        let ranges = self.iram.ranges();
        ascending("iram", &ranges)?;
        let all = Span::new(8, self.iram.size.into());
        if let Some(bad) = ranges.iter().find(|r| !all.contains(**r)) {
            return Err(format!("[iram] the range {bad} is not within {all}"));
        }
        let registers = self.iram.registers;
        if !matches!(registers.count, 8 | 16 | 24) {
            return Err(format!("[iram] registers: count = {}: the compiler can use 8, 16 or 24", registers.count));
        }
        if !ranges.iter().any(|r| r.contains(registers.span())) {
            return Err(format!("[iram] registers: {} is not within the ranges", registers.span()));
        }
        if registers.span().end > 0x80 {
            return Err(format!(
                "[iram] registers: {} is not below 0x80, where an instruction can name an address",
                registers.span()
            ));
        }

        for (name, task) in &self.tasks {
            let bytes = match (task.range, task.size) {
                (Some(range), None) => range.end - range.start,
                (None, Some(size)) => size.into(),
                _ => return Err(format!("[tasks.{name}] needs either a range or a size")),
            };
            if bytes < 2 {
                return Err(format!("[tasks.{name}] a task needs at least 2 bytes, for the address where it begins"));
            }
        }
        let mut free = ranges;
        cut(&mut free, registers.span());
        for (table, stack) in self.fixed_stacks() {
            if !free.iter().any(|r| r.contains(stack)) {
                return Err(format!(
                    "{table} {stack} is not within the ranges of [iram] without the virtual registers and other stacks"
                ));
            }
            cut(&mut free, stack);
        }

        if free.len() > MAX_RANGES {
            return Err(format!(
                "[iram] has more than {MAX_RANGES} ranges without the virtual registers and the stacks"
            ));
        }

        if self.interrupts.priorities == 0 {
            return Err("[interrupts] priorities = 0: a chip has at least one".into());
        }
        if let Some(register) = self.interrupts.priority_registers.iter().flatten().find(|register| **register < 0x80) {
            return Err(format!("[interrupts] priority_registers: {register:#04x} is not a special function register"));
        }
        if self.interrupts.count > 0 {
            if u32::from(self.interrupts.step) < JUMP {
                return Err(format!("[interrupts] step: a vector takes {JUMP} bytes"));
            }
            let code = self.code.ranges[0];
            let vectors = Span::new(self.vector(0), self.vector(self.interrupts.count - 1) + JUMP);
            if !Span::new(code.start + JUMP, code.end).contains(vectors) {
                return Err(format!(
                    "[interrupts] the vectors, {vectors}, are not within the first range of [code] after its first \
                     {JUMP} bytes"
                ));
            }
        }
        Ok(())
    }

    /// XDATA for variables. Empty for a chip that has none.
    pub fn xdata(&self) -> Vec<Span> {
        self.xdata.ranges.clone().unwrap_or_else(|| match self.ram {
            Ram::Xdata => vec![Span::new(0, 0x1_0000)],
            Ram::Idata => vec![],
        })
    }

    /// The SFRs that set the priorities of the interrupts. Empty if the profile does not tell.
    pub fn priority_registers(&self) -> &[u8] {
        let Interrupts { count, step, priorities, .. } = self.interrupts;
        match &self.interrupts.priority_registers {
            Some(registers) => registers,
            // Other interrupts, or more priorities, need other registers.
            None if (count, step, priorities) == (6, 8, 2) && self.vector(0) == JUMP => &[0xb7, 0xb8],
            None => &[],
        }
    }

    /// Whether nothing runs before the image. What begins elsewhere, or relies on others for the startup, is started by
    /// other code.
    pub fn starts_at_reset(&self) -> bool {
        self.code.ranges[0].start == 0 && self.startup == Startup::default()
    }

    /// The address of the vector of interrupt `number`.
    pub fn vector(&self, number: u8) -> u32 {
        let first = self.interrupts.first.map_or(self.code.ranges[0].start + JUMP, u32::from);
        first + u32::from(number) * u32::from(self.interrupts.step)
    }

    /// Internal RAM for variables: the ranges without the virtual registers, the stacks at fixed places and what is
    /// reserved.
    pub fn iram_for_variables(&self) -> Vec<Span> {
        let mut free = self.iram.ranges();
        cut(&mut free, self.iram.registers.span());
        self.fixed_stacks().for_each(|(_, stack)| cut(&mut free, stack));
        self.reserved.iter().for_each(|place| cut(&mut free, *place));
        free
    }

    /// The fixed place of the stack of a task, if it has one.
    pub fn task_range(&self, name: &str) -> Option<Span> {
        self.tasks.get(name)?.range
    }

    /// The stacks that have a range in the profile, with the name of its table.
    pub fn fixed_stacks(&self) -> impl Iterator<Item = (String, Span)> {
        let tasks = self.tasks.iter().filter_map(|(name, task)| Some((format!("[tasks.{name}]"), task.range?)));
        self.stack.range.map(|range| ("[stack]".into(), range)).into_iter().chain(tasks)
    }
}

impl Iram {
    pub fn size(&self) -> u32 {
        self.size.into()
    }

    fn ranges(&self) -> Vec<Span> {
        self.ranges.clone().unwrap_or_else(|| vec![Span::new(8, self.size.into())])
    }
}

impl Registers {
    pub fn span(self) -> Span {
        Span::new(self.first.into(), u32::from(self.first) + u32::from(self.count))
    }
}

/// Takes `hole` out of `ranges`.
fn cut(ranges: &mut Vec<Span>, hole: Span) {
    *ranges = ranges.iter().flat_map(|r| r.without(hole)).collect();
}

fn ascending(table: &str, ranges: &[Span]) -> Result<(), String> {
    match ranges.windows(2).find(|w| w[0].end > w[1].start) {
        Some(w) => Err(format!("[{table}] the ranges {} and {} overlap or are not in ascending order", w[0], w[1])),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn error(text: &str) -> String {
        Profile::parse(text).expect_err(text)
    }

    #[test]
    fn the_documented_defaults_are_the_real_ones() {
        let mut documented = Profile::parse(include_str!("../default.toml")).unwrap();
        assert_eq!(documented.xdata.ranges.take(), Some(Profile::default().xdata()));
        assert_eq!(documented.iram.ranges.take(), Some(Iram::default().ranges()));
        assert_eq!(documented.interrupts.first.take(), Some(Profile::default().vector(0) as u16));
        assert_eq!(
            documented.interrupts.priority_registers.take().as_deref(),
            Some(Profile::default().priority_registers())
        );
        assert_eq!(documented, Profile::default());
        assert_eq!(Profile::parse("").unwrap(), Profile::default());
    }

    #[test]
    fn keys_that_do_not_exist_are_errors() {
        for text in ["speed = 1", "[code]\nstart = 0", "[iram]\nsise = 128", "[budget]\nstack = 9", "[stak]\nsize = 9"]
        {
            assert!(error(text).contains("unknown field"), "{}", error(text));
        }
    }

    #[test]
    fn an_error_of_the_file_names_its_line() {
        assert!(error("ram = \"xdata\"\n[code]\nranges = [[0, 65536]]").contains("line 3"));
        assert!(error("[xdata]\nranges = [[2, 1]]").contains("ends before it starts"));
    }

    #[test]
    fn values_that_do_not_fit_together_are_errors() {
        for (text, part) in [
            ("[code]\nranges = []", "[code] has no ranges"),
            ("[xdata]\nranges = [[0, 9], [9, 20]]", "overlap"),
            ("[xdata]\nranges = [[20, 30], [0, 9]]", "ascending"),
            ("[xdata]\nranges = []", "needs at least one range"),
            ("[xdata]\nranges = [[1,1],[3,3],[5,5],[7,7],[9,9],[11,11],[13,13],[15,15],[17,17]]", "more than 8"),
            ("[iram]\nsize = 64", "128 or 256"),
            ("[iram]\nsize = 128\nranges = [[8, 200]]", "not within"),
            ("[iram]\nranges = [[0, 127]]", "not within"),
            ("[iram]\nranges = [[0x50, 0x7f]]", "registers"),
            ("[iram]\nregisters = { first = 0x30, count = 12 }", "8, 16 or 24"),
            ("[iram]\nregisters = { first = 0x00, count = 8 }", "not within the ranges"),
            ("[iram]\nregisters = { first = 0x70, count = 24 }", "below 0x80"),
            ("[stack]\nrange = [0x40, 0x7f]", "[stack]"),
            ("[stack.outside]\nmemcpy = 2", "\"memcpy\" is not an address in CODE"),
            ("[stack.outside]\n0x10000 = 2", "\"0x10000\" is not an address in CODE"),
            ("[stack.outside]\n0x1234 = 256", "expected u8"),
            ("[tasks.a]", "[tasks.a] needs either a range or a size"),
            ("[tasks.a]\nrange = [0x80, 0x8f]\nsize = 16", "[tasks.a] needs either a range or a size"),
            ("[tasks.a]\nrange = [0x40, 0x4f]", "[tasks.a] 0x0040 to 0x004f is not within"),
            ("[tasks.a]\nrange = [0x80, 0x8f]\n[stack]\nrange = [0x8f, 0xff]", "[tasks.a] 0x0080 to 0x008f is not"),
            ("[tasks.a]\nrange = [0x80, 0x8f]\n[tasks.b]\nrange = [0x88, 0x8a]", "[tasks.b] 0x0088 to 0x008a is not"),
            ("[tasks.a]\nsize = 1", "[tasks.a] a task needs at least 2 bytes"),
            ("[tasks.a]\nrange = [0x80, 0x80]", "[tasks.a] a task needs at least 2 bytes"),
            ("[tasks.a]\nsise = 9", "unknown field"),
            ("[interrupts]\nstep = 2", "3 bytes"),
            ("[interrupts]\nfirst = 2", "[interrupts]"),
            ("[interrupts]\npriorities = 0", "at least one"),
            ("[code]\nranges = [[0, 0x1f]]", "[interrupts]"),
            ("[interrupts]\npriority_registers = [0xb8, 0x38]", "[interrupts] priority_registers: 0x38 is not"),
        ] {
            assert!(error(text).contains(part), "{text}: {}", error(text));
        }
    }

    #[test]
    fn a_chip_with_references_to_internal_ram_has_xdata_only_if_the_profile_says_so() {
        let xdata = |text| Profile::parse(text).unwrap().xdata();
        assert_eq!(xdata("ram = \"idata\""), []);
        assert_eq!(xdata("ram = \"idata\"\n[xdata]\nranges = []"), []);
        assert_eq!(xdata("ram = \"idata\"\n[xdata]\nranges = [[0, 0xff]]"), [Span::new(0, 0x100)]);
    }

    #[test]
    fn vectors_follow_the_start_of_code() {
        let profile = Profile::parse("[code]\nranges = [[0x4000, 0x7fff]]").unwrap();
        assert_eq!((profile.vector(0), profile.vector(2)), (0x4003, 0x4013));
    }

    #[test]
    fn the_priority_registers_are_known_for_the_interrupts_of_the_8052_only() {
        let registers = |text| Profile::parse(&format!("[interrupts]\n{text}")).unwrap().priority_registers().to_vec();
        for text in ["", "count = 6\nfirst = 3\nstep = 8\npriorities = 2"] {
            assert_eq!(registers(text), [0xb7, 0xb8]);
        }
        for text in ["count = 5", "count = 7", "first = 11", "step = 4", "priorities = 4", "priority_registers = []"] {
            assert_eq!(registers(text), [], "{text}");
        }
        assert_eq!(registers("priorities = 4\npriority_registers = [0xa9, 0xb9]"), [0xa9, 0xb9]);
    }

    #[test]
    fn functions_outside_of_the_image() {
        let profile = Profile::parse("[stack.outside]\n0x321e = 7\n\"0x4F\" = 0\n80 = 2").unwrap();
        assert_eq!(profile.stack.outside, BTreeMap::from([(Address(0x321e), 7), (Address(0x4f), 0), (Address(80), 2)]));
    }

    #[test]
    fn whether_reset_starts_the_image() {
        let starts = |text| Profile::parse(text).unwrap().starts_at_reset();
        assert!(starts(""));
        for text in [
            "[code]\nranges = [[0x4000, 0x7fff]]",
            "[startup]\nstack = false",
            "[startup]\ncopy = false",
            "[startup]\nclear = false",
        ] {
            assert!(!starts(text), "{text}");
        }
    }

    #[test]
    fn variables_get_what_registers_and_stack_leave() {
        let free = |text| Profile::parse(text).unwrap().iram_for_variables();
        assert_eq!(free(""), [Span::new(0x08, 0x30), Span::new(0x48, 0x100)]);
        assert_eq!(
            free("[stack]\nrange = [0x80, 0xbf]"),
            [Span::new(0x08, 0x30), Span::new(0x48, 0x80), Span::new(0xc0, 0x100)]
        );
        assert_eq!(
            free("[stack]\nrange = [0xc0, 0xff]\n[tasks.a]\nrange = [0x80, 0x9f]\n[tasks.b]\nsize = 30"),
            [Span::new(0x08, 0x30), Span::new(0x48, 0x80), Span::new(0xa0, 0xc0)]
        );
        assert_eq!(free("[iram]\nsize = 128\nranges = [[0x30, 0x5f]]"), [Span::new(0x48, 0x60)]);
        assert_eq!(free("[iram]\nsize = 128\nregisters = { first = 0x08, count = 8 }"), [Span::new(0x10, 0x80)]);
        assert_eq!(
            free("[iram]\nregisters = { first = 0x70, count = 16 }"),
            [Span::new(0x08, 0x70), Span::new(0x80, 0x100)]
        );
    }
}
