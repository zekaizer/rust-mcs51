//! The linker script that a profile stands for.

use std::collections::BTreeMap;
use std::fmt::Write;

use crate::elf::Elf;
use crate::profile::{JUMP, Profile, Span};
use crate::sdcc::{Objects, Places};
use crate::stack::Context;

/// Output sections. `numbered` gives those for the second range of a memory and later ones a name of their own.
const RESET: &str = ".reset";
const VECTOR: &str = ".vector";
const TEXT: &str = ".text";
pub const DATA: &str = ".data";
pub const BSS: &str = ".bss";
pub const LOCALS: &str = ".locals";
pub const IRAM_DATA: &str = ".iram.data";
pub const IRAM: &str = ".iram";
/// Variables of one bit. Addresses and sizes count bits.
pub const BITS: &str = ".bits";
/// Bytes of internal RAM that objects share. Each object has a section at that place.
pub const OVERLAY: &str = ".overlay";

/// Patterns for the sections that the backend, the runtime library and other objects use.
const CODE_SECTIONS: &str = "*(.mcs51.common .mcs51.common.* .text .text.* .rodata .rodata.* .mcs51.code.rodata \
                             .mcs51.code.rodata.* .mcs51.code.bss .mcs51.code.bss.*)";
const DATA_SECTIONS: &str = "*(.data .data.* .mcs51.xdata.init .mcs51.xdata.init.*)";
/// Locals at fixed places. Nothing expects them to be cleared, so they stay apart from the statics.
const LOCALS_SECTIONS: &str = "*(.bss.mcs51.overlay .mcs51.xdata.bss.__mcs51_locals)";
const BSS_SECTIONS: &str = "*(.bss .bss.* .mcs51.xdata.bss .mcs51.xdata.bss.* COMMON)";
const IRAM_DIRECT_DATA_SECTIONS: &str = "*(.mcs51.data1 .mcs51.data1.init .mcs51.data1.init.*)";
const IRAM_DATA_SECTIONS: &str = "*(.mcs51.data2 .mcs51.data2.init .mcs51.data2.init.*)";
const IRAM_DIRECT_SECTIONS: &str = "*(.mcs51.data1.bss .mcs51.data1.bss.*)";
const IRAM_SECTIONS: &str = "*(.mcs51.data2.bss .mcs51.data2.bss.*)";

/// Code of other compilers that gives variables their values. It runs behind our steps and falls through at its end.
const INIT_SECTIONS: &str = "*(.mcs51.start.init .mcs51.start.init.*)";

const NO_COPY: &str = "a static has an initial value, but the profile has [startup] copy = false";

/// A part of the startup code: the input section `.mcs51.start.<name>`.
pub struct Step {
    name: String,
    /// The program needs the step if it has one of these output sections.
    sections: Vec<String>,
}

impl Step {
    pub fn is_needed(&self, elf: &Elf) -> bool {
        elf.sections.iter().any(|s| self.sections.contains(&s.name))
    }
}

/// The steps that the profile allows and that a program may turn out not to need, in the order of `startup.s`.
pub fn startup(profile: &Profile) -> Vec<Step> {
    let step = |name: String, sections| Step { name, sections };
    let vectors = (0..profile.interrupts.count).map(|n| format!("{VECTOR}.{n}")).collect();
    let mut steps = vec![step("reset".into(), vectors)];
    let mut each = |wanted: bool, name: &str, section: &str, ranges: usize| {
        steps.extend((0..ranges).filter(|_| wanted).map(|i| step(format!("{name}.{i}"), vec![numbered(section, i)])));
    };
    let (xdata, iram) = (profile.xdata().len(), profile.iram_for_variables().len());
    each(profile.startup.copy, "copy", DATA, xdata);
    each(profile.startup.clear, "clear", BSS, xdata);
    each(profile.startup.copy, "copy_iram", IRAM_DATA, iram);
    each(profile.startup.clear, "clear_iram", IRAM, iram);
    if profile.startup.clear {
        steps.push(step("clear_iram.bits".into(), vec![BITS.into()]));
    }
    steps
}

/// The linker script for `profile`, whose origin the first line names, with these steps of the startup code and with
/// this many bytes for the stack of each task. `objects` are those of SDCC, and `places` what they need.
pub fn generate(
    profile: &Profile,
    origin: &str,
    startup: &[Step],
    tasks: &BTreeMap<String, u32>,
    objects: &Objects,
    places: &Places,
) -> String {
    let mut script = Script { text: String::new(), asserts: String::new() };
    // No object may touch two addresses: at 0 a reference would be null, and an end at 0x10000 does not fit in a
    // pointer. In CODE, 0 is the place of the reset vector.
    let usable = |first| move |r: &Span| Span::new(r.start.max(first), r.end.min(0xffff));
    let code = profile.code.ranges.iter().map(usable(0)).collect::<Vec<_>>();
    let mut xdata = profile.xdata().iter().map(usable(1)).collect::<Vec<_>>();
    if xdata.is_empty() {
        // A variable in XDATA then does not fit, like one that is too large.
        xdata.push(Span::new(1, 1));
    }
    let iram = profile.iram_for_variables();

    script.line(&format!("/* Made by mcs51-ld from {origin}. */"));
    script.line("ENTRY(__mcs51_start)");
    script.chip(profile);
    // For the runtime library, which is compiled without knowing their place.
    script.line(&format!("__mcs51_registers = {:#x};", profile.iram.registers.first));
    script.line("MEMORY {");
    for (name, ranges) in [("CODE", &code), ("XDATA", &xdata), ("IRAM", &iram)] {
        for (i, r) in ranges.iter().enumerate() {
            script.line(&format!(
                "  {name}{i} : ORIGIN = {:#x}, LENGTH = {:#x}",
                r.start,
                r.end.saturating_sub(r.start)
            ));
        }
    }
    let (regions, sections) = objects.script(places);
    // Only for the message about what is in it: the linker wants a region for every section.
    script.line(&format!("{regions}  UNSUPPORTED : ORIGIN = 0, LENGTH = 0x10000\n}}\nSECTIONS {{\n{sections}"));
    script.vectors(profile, code[0].start, startup);
    script.code(profile, code.len(), startup);
    script.xdata(profile, xdata.len(), code.len() - 1);
    script.iram(profile, &iram, code.len() - 1, tasks);
    script.bits(profile, places.bits);
    script.line("}");
    script.text + &script.asserts
}

fn numbered(section: &str, range: usize) -> String {
    if range == 0 { section.into() } else { format!("{section}.{range}") }
}

/// False for a section that the script did not mention: the linker puts it anywhere.
pub fn has_place_for(section: &str) -> bool {
    [RESET, VECTOR, TEXT, DATA, BSS, LOCALS, IRAM, BITS, OVERLAY].iter().any(|s| section.starts_with(s))
}

/// What the variables left of the last range of internal RAM. The stacks without a range in the profile are here.
pub fn room_for_stacks(profile: &Profile, elf: &Elf) -> Span {
    let ranges = profile.iram_for_variables();
    let Some(last) = ranges.last() else { return Span::new(0, 0) };
    let names = [IRAM_DATA, IRAM].map(|s| numbered(s, ranges.len() - 1));
    let variables = elf.sections.iter().filter(|s| names.contains(&s.name));
    Span::new(variables.map(|s| s.address + s.size).max().unwrap_or(last.start), last.end)
}

/// The ranges of internal RAM for variables, with the bytes that these take there.
pub fn taken(profile: &Profile, elf: &Elf) -> Vec<(Span, u32)> {
    let size = |section: String| elf.sections.iter().filter(|s| s.name == section).map(|s| s.size).sum::<u32>();
    let ranges = profile.iram_for_variables().into_iter().enumerate();
    ranges.map(|(i, range)| (range, size(numbered(IRAM_DATA, i)) + size(numbered(IRAM, i)))).collect()
}

/// The place of the stack of `context`. `None` if only whoever starts the image knows it, or if another linker script
/// made the image.
pub fn stack(profile: &Profile, elf: &Elf, context: &Context) -> Option<Span> {
    let place = |name: &str| {
        let [start, end] = ["start", "end"].map(|end| elf.symbols.get(&format!("__mcs51_{name}stack_{end}")).copied());
        Some(Span::new(start?, end?))
    };
    match context {
        Context::Program if profile.stack.range.is_some() => profile.stack.range,
        Context::Program => place("").filter(|_| profile.startup.stack),
        Context::Task(name) => place(&format!("task_{name}_")),
    }
}

/// The interrupts that have a handler, each with the address of its vector.
pub fn handlers(elf: &Elf) -> impl Iterator<Item = (u8, u16)> {
    let number = |section: &str| section.strip_prefix(VECTOR)?.strip_prefix('.')?.parse().ok();
    elf.sections.iter().filter_map(move |s| Some((number(&s.name)?, s.address as u16)))
}

struct Script {
    text: String,
    asserts: String,
}

impl Script {
    fn line(&mut self, line: &str) {
        self.text.push_str(line);
        self.text.push('\n');
    }

    fn assert(&mut self, condition: &str, message: &str) {
        writeln!(self.asserts, "ASSERT({condition}, \"{message}\")").unwrap();
    }

    /// The memory of the chip as symbols, for the program `mcs51-emu`: cargo gives it no more than the ELF file.
    fn chip(&mut self, profile: &Profile) {
        self.line(&format!("__mcs51_iram_size = {:#x};", profile.iram.size()));
        for (i, r) in profile.xdata().iter().enumerate() {
            self.line(&format!("__mcs51_xdata_{i}_first = {:#x};", r.start));
            self.line(&format!("__mcs51_xdata_{i}_last = {:#x};", r.end - 1));
        }
    }

    /// The jump over the vectors and those that have a handler. The code follows the last of these.
    fn vectors(&mut self, profile: &Profile, start: u32, startup: &[Step]) {
        if startup.iter().any(|s| s.name == "reset") {
            self.line(&format!("  {RESET} {start:#x} : {{ KEEP(*(.mcs51.start.reset)) }} > CODE0"));
        }
        let mut end = format!("{start:#x} + SIZEOF({RESET})");
        for n in 0..profile.interrupts.count {
            let (section, address) = (format!("{VECTOR}.{n}"), profile.vector(n));
            self.line(&format!("  {section} {address:#x} : {{ KEEP(*(.mcs51.vector.{n})) }} > CODE0"));
            end = format!("MAX({end}, SIZEOF({section}) ? {:#x} : 0)", address + JUMP);
            // The processor would run the address of a handler that the backend did not turn into a jump.
            self.assert(
                &format!("SIZEOF({section}) == 0 || SIZEOF({section}) == {JUMP}"),
                &format!("the vector of interrupt {n} is not a jump to one handler"),
            );
        }
        self.line(&format!("  __mcs51_vectors_end = {end};"));
        self.line(&format!("  {VECTOR}.none : {{ KEEP(*(.mcs51.vector.*)) }} > CODE0"));
        self.assert(
            &format!("SIZEOF({VECTOR}.none) == 0"),
            &format!(
                "a handler is for an interrupt that the profile does not have ([interrupts] count = {})",
                profile.interrupts.count
            ),
        );
    }

    fn code(&mut self, profile: &Profile, ranges: usize, startup: &[Step]) {
        // An object from an assembler can ask for an alignment, and the linker does not apply it to a given address.
        self.line(&format!("  {TEXT} ALIGN(__mcs51_vectors_end, ALIGNOF({TEXT})) : {{\n    __mcs51_start = .;"));
        if profile.startup.stack {
            self.line("    KEEP(*(.mcs51.start.stack))");
        }
        for step in startup.iter().filter(|s| s.name != "reset") {
            self.line(&format!("    KEEP(*(.mcs51.start.{}))", step.name));
        }
        self.line(&format!(
            "    __mcs51_init_start = .;\n    KEEP({INIT_SECTIONS})\n    __mcs51_init_end = .;\n    \
             KEEP(*(.mcs51.start.main))\n    {CODE_SECTIONS}\n  }} > CODE0"
        ));
        if !profile.startup.copy {
            self.assert("__mcs51_init_start == __mcs51_init_end", NO_COPY);
        }
        for i in 1..ranges {
            self.line(&format!("  {} : {{ {CODE_SECTIONS} }} > CODE{i}", numbered(TEXT, i)));
        }
    }

    /// The initial values follow the code in its last range.
    fn xdata(&mut self, profile: &Profile, ranges: usize, last_code: usize) {
        // `ld.lld` rejects a program with initial values unless the script has these names.
        self.line(&format!(
            "  __mcs51_data_start = ADDR({DATA});\n  __mcs51_data_end = ADDR({DATA}) + SIZEOF({DATA});\n  \
             __mcs51_data_load = LOADADDR({DATA});"
        ));
        for i in 0..ranges {
            let [data, locals, bss] = [DATA, LOCALS, BSS].map(|s| numbered(s, i));
            self.line(&format!(
                "  {data} : {{ {DATA_SECTIONS} }} > XDATA{i} AT> CODE{last_code}\n  \
                 {locals} (NOLOAD) : {{ {LOCALS_SECTIONS} }} > XDATA{i}\n  \
                 {bss} (NOLOAD) : {{ {BSS_SECTIONS} }} > XDATA{i}"
            ));
            self.bounds(&format!("__mcs51_copy_{i}"), &data);
            self.byte_symbols(&format!("__mcs51_copy_{i}_load"), &format!("LOADADDR({data})"));
            self.bounds(&format!("__mcs51_clear_{i}"), &bss);
            if !profile.startup.copy {
                self.assert(&format!("SIZEOF({data}) == 0"), NO_COPY);
            }
            if !profile.startup.clear {
                self.assert(
                    &format!("SIZEOF({bss}) == 0"),
                    "a static needs to be cleared, but the profile has [startup] clear = false",
                );
            }
        }
    }

    /// The symbols that `startup.s` uses for the place of `section`.
    fn bounds(&mut self, name: &str, section: &str) {
        self.line(&format!("  {name}_start = ADDR({section});"));
        self.byte_symbols(&format!("{name}_start"), &format!("ADDR({section})"));
        self.byte_symbols(&format!("{name}_end"), &format!("ADDR({section}) + SIZEOF({section})"));
    }

    fn byte_symbols(&mut self, name: &str, value: &str) {
        self.line(&format!("  {name}_lo = ({value}) & 0xff;\n  {name}_hi = (({value}) >> 8) & 0xff;"));
    }

    /// Variables that need the short instructions for the first 128 bytes come first.
    fn iram(&mut self, profile: &Profile, ranges: &[Span], last_code: usize, tasks: &BTreeMap<String, u32>) {
        for i in 0..ranges.len() {
            let [data, section] = [IRAM_DATA, IRAM].map(|s| numbered(s, i));
            self.line(&format!(
                "  {data} : {{\n    {IRAM_DIRECT_DATA_SECTIONS}\n    __mcs51_direct_data_{i}_end = .;\n    \
                 {IRAM_DATA_SECTIONS}\n  }} > IRAM{i} AT> CODE{last_code}\n  \
                 {section} (NOLOAD) : {{\n    {IRAM_DIRECT_SECTIONS}\n    __mcs51_direct_{i}_end = .;\n    \
                 {IRAM_SECTIONS}\n    __mcs51_iram_{i}_end = .;\n  }} > IRAM{i}"
            ));
            for (end, section) in [("direct_data", &data), ("direct", &section)] {
                self.assert(
                    &format!("__mcs51_{end}_{i}_end <= 0x80 || __mcs51_{end}_{i}_end == ADDR({section})"),
                    "the variables with direct addresses do not fit below 0x80 in internal RAM",
                );
            }
            self.bounds(&format!("__mcs51_copy_iram_{i}"), &data);
            self.line(&format!("  __mcs51_copy_iram_{i}_load = LOADADDR({data});"));
            self.bounds(&format!("__mcs51_clear_iram_{i}"), &section);
            if !profile.startup.copy {
                self.assert(&format!("SIZEOF({data}) == 0"), NO_COPY);
            }
            if !profile.startup.clear {
                self.assert(
                    &format!("SIZEOF({section}) == 0"),
                    "a variable in internal RAM needs to be cleared, but the profile has [startup] clear = false",
                );
            }
        }
        self.stacks(profile, ranges, tasks);
        self.line("  .unsupported (NOLOAD) : { *(.mcs51.pdata* .mcs51.bit .mcs51.bit.init*) } > UNSUPPORTED");
        self.assert(
            "SIZEOF(.unsupported) == 0",
            "a variable is in PDATA, or a bit has an initial value: the startup code cannot do it",
        );
    }

    /// The step of the startup code for bit variables clears their bytes.
    fn bits(&mut self, profile: &Profile, bytes: Span) {
        self.line(&format!(
            "  __mcs51_clear_iram_bits_start_lo = {:#x};\n  __mcs51_clear_iram_bits_end_lo = {:#x};",
            bytes.start, bytes.end
        ));
        if !profile.startup.clear {
            self.assert(
                &format!("SIZEOF({BITS}) == 0"),
                "a bit variable needs to be cleared, but the profile has [startup] clear = false",
            );
        }
    }

    /// The stacks of the tasks follow the variables, and that of the program follows them.
    fn stacks(&mut self, profile: &Profile, ranges: &[Span], tasks: &BTreeMap<String, u32>) {
        let mut place = |name: &str, start: &str, end: &str| {
            self.line(&format!("  __mcs51_{name}stack_start = {start};\n  __mcs51_{name}stack_end = {end};"));
        };
        let fixed = |range: Span| [range.start, range.end].map(|address| format!("{address:#x}"));
        let (mut next, end) = match ranges.last() {
            Some(last) => (format!("__mcs51_iram_{}_end", ranges.len() - 1), last.end),
            None => ("0".into(), 0),
        };
        for (task, size) in tasks {
            let name = format!("task_{task}_");
            if let Some(range) = profile.task_range(task) {
                let [start, end] = fixed(range);
                place(&name, &start, &end);
            } else {
                place(&name, &next, &format!("__mcs51_{name}stack_start + {size}"));
                next = format!("__mcs51_{name}stack_end");
            }
        }
        let [start, end] = profile.stack.range.map_or_else(|| [next, format!("{end:#x}")], fixed);
        place("", &start, &end);
        if let Some(size) = profile.stack.size.filter(|_| profile.startup.stack) {
            self.assert(
                &format!("__mcs51_stack_end - __mcs51_stack_start >= {size}"),
                &format!("less than {size} bytes of internal RAM are left for the stack"),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script(profile: &str, tasks: &BTreeMap<String, u32>) -> String {
        let (objects, places) = (Objects::default(), Places::default());
        generate(&Profile::parse(profile).unwrap(), "a test", &[], tasks, &objects, &places)
    }

    #[test]
    fn the_image_says_which_memory_the_chip_has() {
        let profile = "[iram]\nsize = 128\n[xdata]\nranges = [[0x0000, 0x07ff], [0xfff0, 0xffff]]";
        let script = script(profile, &BTreeMap::new());
        for symbol in [
            "__mcs51_iram_size = 0x80;",
            "__mcs51_xdata_0_first = 0x0;",
            "__mcs51_xdata_0_last = 0x7ff;",
            "__mcs51_xdata_1_first = 0xfff0;",
            "__mcs51_xdata_1_last = 0xffff;",
        ] {
            assert!(script.contains(symbol), "{symbol} is not in {script}");
        }
    }

    /// The assignments of the script to symbols for stacks.
    fn stacks(profile: &str, tasks: &[(&str, u32)]) -> Vec<String> {
        let tasks = tasks.iter().map(|(name, size)| (name.to_string(), *size)).collect();
        let script = script(profile, &tasks);
        let is_stack = |line: &&str| line.contains("_stack_") && line.contains(" = ") && !line.contains("ASSERT");
        script.lines().filter(is_stack).map(|line| line.trim().to_string()).collect()
    }

    #[test]
    fn the_stacks_follow_the_variables() {
        assert_eq!(stacks("", &[]), ["__mcs51_stack_start = __mcs51_iram_1_end;", "__mcs51_stack_end = 0x100;"]);
        assert_eq!(
            stacks("[tasks.b]\nrange = [0x08, 0x17]", &[("c", 30), ("b", 9), ("a", 20)]),
            [
                "__mcs51_task_a_stack_start = __mcs51_iram_1_end;",
                "__mcs51_task_a_stack_end = __mcs51_task_a_stack_start + 20;",
                "__mcs51_task_b_stack_start = 0x8;",
                "__mcs51_task_b_stack_end = 0x18;",
                "__mcs51_task_c_stack_start = __mcs51_task_a_stack_end;",
                "__mcs51_task_c_stack_end = __mcs51_task_c_stack_start + 30;",
                "__mcs51_stack_start = __mcs51_task_c_stack_end;",
                "__mcs51_stack_end = 0x100;",
            ]
        );
        assert_eq!(
            stacks("[stack]\nrange = [0xc0, 0xff]", &[("a", 20)]),
            [
                "__mcs51_task_a_stack_start = __mcs51_iram_1_end;",
                "__mcs51_task_a_stack_end = __mcs51_task_a_stack_start + 20;",
                "__mcs51_stack_start = 0xc0;",
                "__mcs51_stack_end = 0x100;",
            ]
        );
    }

    #[test]
    fn the_image_says_where_the_stacks_are() {
        let symbols = [
            ("__mcs51_task_a_stack_start", 0x50),
            ("__mcs51_task_a_stack_end", 0x64),
            ("__mcs51_stack_start", 0x64),
            ("__mcs51_stack_end", 0x100),
        ];
        let elf = Elf { symbols: symbols.map(|(name, value)| (name.into(), value)).into(), ..Elf::default() };
        let place = |profile, context| stack(&Profile::parse(profile).unwrap(), &elf, &context);
        assert_eq!(place("", Context::Task("a".into())), Some(Span::new(0x50, 0x64)));
        assert_eq!(place("", Context::Task("b".into())), None);
        assert_eq!(place("", Context::Program), Some(Span::new(0x64, 0x100)));
        // The symbols then have the place that the startup code would give the stack.
        assert_eq!(place("[startup]\nstack = false", Context::Program), None);
        let fixed = "[startup]\nstack = false\n[stack]\nrange = [0xc0, 0xff]";
        assert_eq!(place(fixed, Context::Program), Some(Span::new(0xc0, 0x100)));
    }
}
