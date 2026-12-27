//! C and assembly of SDCC in the link. `docs/sdcc.md` is about the use.
//!
//! `ld.lld` reads ELF files only. So this puts an ELF file in the place of each `.rel` file, and an archive of ELF files
//! in that of each library with such files. What the objects need beyond that depends on which of them the program
//! uses, so the answer comes from a first linked program.

mod archive;
mod calls;
mod elf;
mod layout;
mod object;
mod rel;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};

use crate::elf::Elf;
use crate::profile::{MAX_RANGES, Profile, Span};
use crate::script::{BITS, BSS, DATA, LOCALS, OVERLAY};
use archive::Member;
use object::{Facts, Use};
use rel::Module;

pub use layout::{Layout, Place, Shared, Variable, short};
pub use object::MARK;
pub use object::Part;
pub use rel::Memory;

/// The objects of SDCC on the command line and in its libraries.
#[derive(Default)]
pub struct Objects {
    /// By the name that messages use, `file.rel` or `library.lib(member.rel)`. The error is for a member of a library
    /// that cannot be converted. It does not matter unless the program needs the member.
    objects: BTreeMap<String, Result<Facts, String>>,
}

impl Objects {
    /// Converts what `args` name, into files in `directory`, and names these instead.
    pub fn convert(args: &mut Vec<String>, directory: &Path) -> Result<Objects, String> {
        let mut objects = Objects::default();
        let folders = crate::values(args, "-L").map(PathBuf::from).collect::<Vec<_>>();
        let mut converted = Vec::new();
        // rustc names a library once for each crate that wants it.
        let mut known = BTreeMap::new();
        let mut rest = std::mem::take(args).into_iter();
        while let Some(arg) = rest.next() {
            let mut given = vec![arg];
            let file = match given[0].strip_prefix("-l") {
                Some("") => {
                    given.extend(rest.next());
                    given.get(1).and_then(|name| library(name, &folders))
                }
                Some(name) => library(name, &folders),
                None => Some(PathBuf::from(&given[0])).filter(|file| !given[0].starts_with('-') && file.is_file()),
            };
            let file = match file {
                Some(file) => {
                    let path = fs::canonicalize(&file).map_err(|e| format!("{}: {e}", file.display()))?;
                    if !known.contains_key(&path) {
                        known.insert(path.clone(), objects.file(&file, directory)?);
                    }
                    known[&path].clone()
                }
                None => None,
            };
            match file {
                Some(file) => converted.push(file.display().to_string()),
                None => converted.extend(given),
            }
        }
        *args = converted;
        Ok(objects)
    }

    /// `None` for a file without objects of SDCC.
    fn file(&mut self, file: &Path, directory: &Path) -> Result<Option<PathBuf>, String> {
        let contents = crate::read(file)?;
        let name = file.display().to_string();
        let stem = file.file_stem().unwrap_or_default().display();
        // Files of the same name can come from several folders.
        let number = self.objects.len();
        let (elf, to) = if rel::is_object(&contents) {
            let (elf, facts) = self.object(name, &contents)?;
            facts?;
            (elf, format!("{number}-{stem}.o"))
        } else {
            // `ld.lld` reports a damaged archive.
            let members = archive::read(&contents).unwrap_or_default();
            if !members.iter().any(|m| rel::is_object(m.contents)) {
                return Ok(None);
            }
            let mut converted = Vec::new();
            for Member { name: member, contents } in members {
                let contents = match rel::is_object(contents) {
                    true => self.object(format!("{name}({member})"), contents)?.0,
                    false => contents.to_vec(),
                };
                converted.push(Member { name: member, contents });
            }
            (archive::write(&converted), format!("{number}-{stem}.a"))
        };
        let to = directory.join(to);
        fs::create_dir_all(directory).map_err(|e| format!("{}: {e}", directory.display()))?;
        crate::write(&to, elf)?;
        Ok(Some(to))
    }

    /// The ELF file for the object `name`. The second value is an error if that is only a stand-in.
    fn object(&mut self, mut name: String, contents: &[u8]) -> Result<(Vec<u8>, Result<(), String>), String> {
        if self.objects.contains_key(&name) {
            // A library can have several members of one name.
            name += &format!("#{}", self.objects.len());
        }
        let problem = |problem| format!("{name}:{problem}");
        let module = Module::parse(&String::from_utf8_lossy(contents)).map_err(problem)?;
        let (object, problem) = match object::convert(&module, &name, self.objects.len()) {
            Ok(object) => (object, None),
            Err(e) => (object::placeholder(&module, &name), Some(problem(e))),
        };
        let elf = elf::write(&object.sections, &object.symbols, object.flags);
        self.objects.insert(name, problem.clone().map_or(Ok(object.facts), Err));
        Ok((elf, problem.map_or(Ok(()), Err)))
    }

    /// The objects that are in the linked program, by name.
    fn linked<'a>(&'a self, elf: &Elf) -> Result<Vec<(&'a str, &'a Facts)>, String> {
        let used = self.objects.iter().filter(|(name, _)| elf.files.contains(name));
        used.map(|(name, facts)| Ok((name.as_str(), facts.as_ref().map_err(String::clone)?))).collect()
    }

    /// Finds what does not fit together in the linked program. Returns warnings.
    pub fn check(&self, elf: &Elf, profile: &Profile) -> Result<Vec<String>, String> {
        let linked = self.linked(elf)?;

        // Many objects define the same registers, and usually nobody else uses that. Then a difference does no harm.
        let mut numbers = BTreeMap::new();
        for (name, facts) in &linked {
            for (symbol, value) in &facts.numbers {
                let (other, first) = *numbers.entry(symbol).or_insert((name, value));
                if first != value && linked.iter().any(|(_, facts)| facts.uses.contains(symbol)) {
                    return Err(format!("{symbol} is {first:#x} in {other}, but {value:#x} in {name}"));
                }
            }
        }

        let ranges = &profile.code.ranges;
        let code = Span::new(ranges[0].start, ranges[ranges.len() - 1].end);
        let variables = elf.sections.iter().filter(|s| [DATA, BSS, LOCALS].iter().any(|x| s.name.starts_with(x)));
        for (name, facts) in &linked {
            if let Some((_, place)) = facts.code.iter().find(|(_, place)| !code.contains(*place)) {
                return Err(format!("{name} has CODE at {place}, which is not within the [code] of the profile"));
            }
            for place in &facts.external {
                if variables.clone().any(|s| s.address < place.end && place.start < s.address + s.size) {
                    return Err(format!(
                        "{name} has a variable at {place} in XDATA, where the linker has put other variables. Leave a \
                         hole for it in the ranges of [xdata]"
                    ));
                }
            }
        }
        check_arguments(&linked, elf)
    }

    /// The sections of the linked program that objects can have at one place.
    pub fn shareable<'a>(&'a self, elf: &Elf) -> Result<Vec<&'a Part>, String> {
        let parts = self.linked(elf)?.into_iter().flat_map(|(_, facts)| &facts.parts);
        Ok(parts.filter(|part| part.is_shared() && elf.symbols.contains_key(&part.mark)).collect())
    }

    /// Where the sections of the objects are in the linked program.
    pub fn layout(&self, elf: &Elf, places: &Places) -> Result<Layout, String> {
        let mut layout = Layout::new(places.shared());
        for (name, facts) in self.linked(elf)? {
            layout.add(name, facts.is_c, &facts.parts, |mark| elf.symbols.get(mark).copied());
        }
        Ok(layout)
    }

    /// Internal RAM that the linked program needs at places of its own. `profile` is the one without any of these.
    pub fn places(&self, elf: &Elf, profile: &Profile, wish: &Wish) -> Result<Places, String> {
        let linked = self.linked(elf)?;
        let mut free = profile.iram_for_variables();
        let mut reserved = Vec::<Span>::new();
        let mut reserve = |free: &mut Vec<Span>, place: Span| {
            *free = free.iter().flat_map(|f| f.without(place)).collect();
            if !reserved.contains(&place) {
                reserved.push(place);
            }
        };

        let whole = free.clone();
        for (name, facts) in &linked {
            for bank in &facts.banks {
                let place = Span::new(8 * bank, 8 * bank + 8);
                // Bank 0 is what the compiler calls R0 to R7.
                if *bank != 0 && !whole.iter().any(|f| f.contains(place)) {
                    return Err(format!(
                        "{name} uses register bank {bank}, {place}. The profile must leave these bytes to variables"
                    ));
                }
                if *bank != 0 {
                    reserve(&mut free, place);
                }
            }
            for place in &facts.internal {
                let stacks = profile.fixed_stacks().map(|(_, stack)| stack);
                let mut taken = [profile.iram.registers.span()].into_iter().chain(stacks);
                if let Some(other) = taken.find(|other| other.overlaps(*place)) {
                    return Err(format!(
                        "{name} has a variable at {place}, but the profile has the virtual registers or a stack at {other}"
                    ));
                }
                reserve(&mut free, *place);
            }
        }

        let bank = u32::from(linked.iter().any(|(_, facts)| facts.bit_bank));
        let bits = elf.sections.iter().find(|s| s.name == BITS).map_or(0, |s| s.size);
        let bytes = bank + bits.div_ceil(8);
        let mut bit_bytes = BIT_BYTES;
        if bytes > 0 {
            // At the end of a range they do not split it.
            let ends = free.iter().map(|f| Span::new(f.start.max(BIT_BYTES.start), f.end.min(BIT_BYTES.end)));
            let place = ends.filter(|f| f.start + bytes <= f.end).map(|f| Span::new(f.end - bytes, f.end)).next_back();
            bit_bytes = place.ok_or_else(|| {
                format!("the bit variables need {bytes} bytes next to each other in {BIT_BYTES} of internal RAM")
            })?;
            reserve(&mut free, bit_bytes);
        }
        let overlay = self.overlay(elf, &free, wish)?;
        if let Overlay::Shared(place, _) = overlay {
            reserve(&mut free, place);
        }
        if free.len() > MAX_RANGES {
            return Err(format!("the objects leave more than {MAX_RANGES} ranges of internal RAM for variables"));
        }
        let bits = Span::new(bit_bytes.start + bank, bit_bytes.end);
        Ok(Places { reserved, bank: bit_bytes.start, bits, overlay })
    }

    fn overlay(&self, elf: &Elf, free: &[Span], wish: &Wish) -> Result<Overlay, String> {
        let parts = self.shareable(elf)?;
        let Some(size) = parts.iter().map(|part| part.size).max() else { return Ok(Overlay::Open) };
        // Direct addresses end at 80.
        let place = |f: &Span| Some(Span::new(f.start, f.start + size)).filter(|place| place.end <= f.end.min(0x80));
        // The stack is in the last range, behind the variables. A place there costs its bytes. One before costs nothing if
        // the other variables leave the room, or more if one of them has to go.
        let is_free = |f: &Span| {
            let taken = wish.taken.iter().find(|(range, _)| range.contains(*f));
            taken.is_some_and(|(_, taken)| taken + size <= f.end - f.start) && Some(f) != free.last()
        };
        let (mut places, others) = free.iter().rev().partition::<Vec<_>, _>(|f| is_free(f));
        places.extend(others);
        let places = places.into_iter().filter_map(place).collect::<Vec<_>>();
        let place = wish.place.filter(|_| parts.len() > 1).and_then(|number| places.get(number).copied());
        Ok(place.map_or(Overlay::Apart, |place| {
            Overlay::Shared(place, parts.iter().map(|part| part.section.clone()).collect())
        }))
    }

    /// What the linker script needs for the objects: memory regions, and output sections.
    pub fn script(&self, places: &Places) -> (String, String) {
        let bit = |byte: u32| (byte - BIT_BYTES.start) * 8;
        let Places { bank, bits, overlay, .. } = places;
        let regions = format!(
            "  BITS : ORIGIN = {:#x}, LENGTH = {:#x}\n  FIXED : ORIGIN = 0, LENGTH = 0x10000\n",
            bit(bits.start),
            bit(bits.end) - bit(bits.start)
        );
        let mut sections = format!(
            "  {} = {bank:#x};\n  {} = {:#x};\n  {BITS} (NOLOAD) : {{ *(.mcs51.bit.bss .mcs51.bit.bss.*) }} > BITS\n",
            object::BIT_BANK,
            object::BIT_BANK_BITS,
            bit(*bank)
        );
        // A handler repeats an atomic operation that it has interrupted. They are in the object with `main` in C.
        for symbol in ["start", "end"] {
            writeln!(sections, "  PROVIDE(sdcc_atomic_exchange_rollback_{symbol} = 0);").unwrap();
        }
        let mut code = self.objects.values().flatten().flat_map(|facts| &facts.code).collect::<Vec<_>>();
        // `ld.lld` puts neighbours in one segment, whose size is wrong if the addresses do not ascend.
        code.sort_by_key(|(_, place)| place.start);
        for (section, place) in code {
            let output = section.replace(".mcs51.code.at", FIXED_CODE);
            writeln!(sections, "  {output} {:#x} : {{ KEEP(*({section})) }} > FIXED", place.start).unwrap();
        }
        match overlay {
            Overlay::Open => {
                let parts = self.objects.values().flatten().flat_map(|facts| &facts.parts);
                for (i, part) in parts.filter(|part| part.is_shared()).enumerate() {
                    writeln!(sections, "  {OVERLAY}.{i} (INFO) : {{ *({}) }}", part.section).unwrap();
                }
            }
            Overlay::Shared(place, parts) => {
                writeln!(sections, "  OVERLAY {:#x} : {{", place.start).unwrap();
                for (i, section) in parts.iter().enumerate() {
                    writeln!(sections, "    {OVERLAY}.{i} {{ *({section}) }}").unwrap();
                }
                writeln!(sections, "  }} > FIXED").unwrap();
            }
            Overlay::Apart => {}
        }
        (regions, sections)
    }
}

/// Output sections for code at a fixed address.
pub const FIXED_CODE: &str = ".text.at";

/// The bytes whose bits have addresses.
const BIT_BYTES: Span = Span::new(0x20, 0x30);

/// Places in internal RAM that do not come from the profile alone.
#[derive(Debug, PartialEq)]
pub struct Places {
    /// Bytes that no other variable may have.
    pub reserved: Vec<Span>,
    /// The byte that all objects of SDCC share for bits in registers.
    bank: u32,
    /// The bytes with the bit variables.
    pub bits: Span,
    overlay: Overlay,
}

/// Where objects should have the bytes that they share.
#[derive(Default)]
pub struct Wish {
    /// The number of the place, with the best one first. `None` if they must not share any.
    pub place: Option<usize>,
    /// The ranges of internal RAM in the first link, with the bytes that other variables take there.
    pub taken: Vec<(Span, u32)>,
}

/// Where `OSEG` is, the parameters and locals of functions that call no others.
#[derive(Debug, PartialEq)]
enum Overlay {
    /// Which objects have it is only known behind the first link. There it has no place, and takes no memory.
    Open,
    /// The objects have it at one place, in these sections.
    Shared(Span, Vec<String>),
    /// Each object has bytes of its own.
    Apart,
}

impl Default for Places {
    /// For the first link, which shows what the program needs. All sections have the same size there.
    fn default() -> Places {
        Places { reserved: Vec::new(), bank: BIT_BYTES.start, bits: BIT_BYTES, overlay: Overlay::Open }
    }
}

impl Places {
    /// The bytes that several objects share.
    pub fn shared(&self) -> Option<Span> {
        match self.overlay {
            Overlay::Shared(place, _) => Some(place),
            _ => None,
        }
    }
}

/// The library for `-l name`. The files of SDCC are called `name.lib` or `libname.lib`.
fn library(name: &str, folders: &[PathBuf]) -> Option<PathBuf> {
    let names = match name.strip_prefix(':') {
        Some(file) => vec![file.to_string()],
        None => vec![format!("lib{name}.a"), format!("{name}.lib"), format!("lib{name}.lib")],
    };
    folders.iter().flat_map(|folder| names.iter().map(|name| folder.join(name))).find(|file| file.is_file())
}

/// What to do about arguments in the wrong place.
const DECLARE: &str = "The declaration of a function in C has to say __reentrant where the definition does, and only there. \
                       --stack-auto says it for all functions, and --int-long-reent for those of arithmetic. Both need the \
                       libraries of SDCC in its folders *-stack-auto";

/// Rejects calls between the `linked` objects that pass arguments on the stack to a function that takes them from
/// variables. SDCC compares only the declarations in one file. Returns warnings about calls that do not pass the arguments
/// at all, and about pointers to such functions.
fn check_arguments(linked: &[(&str, &Facts)], elf: &Elf) -> Result<Vec<String>, String> {
    let with_variables = linked.iter().map(|(_, facts)| facts.with_variables()).collect::<Vec<_>>();
    let objects = || linked.iter().zip(&with_variables);
    // The object that says that a function takes its arguments from variables, and whether it defines the function. If no
    // object does that, the function is in Rust, and `ld.lld` makes the variables that any object uses.
    let mut owners = BTreeMap::new();
    for ((name, _), with_variables) in objects() {
        owners.extend(with_variables.iter().map(|function| (*function, (name, false))));
    }
    for ((name, facts), with_variables) in objects() {
        for function in facts.defined_functions() {
            owners.remove(function);
            if with_variables.contains(function) {
                owners.insert(function, (name, true));
            }
        }
    }

    let (mut on_stack, mut without, mut pointers) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    for ((name, facts), with_variables) in objects() {
        for (part, function, how) in &facts.functions {
            let Some((owner, is_definer)) = owners.get(&**function) else { continue };
            // The names of support functions begin with `_` in C. They get values in registers as well.
            let is_support = function.starts_with("__");
            let has_variables = with_variables.contains(&**function);
            let (list, verb) = match how {
                Use::Call(true) if !has_variables => (&mut on_stack, "calls"),
                Use::Call(false) if !has_variables && !is_support => (&mut without, "calls"),
                Use::Address => (&mut pointers, "uses"),
                Use::Call(_) => continue,
            };
            if elf.symbols.contains_key(&facts.parts[*part].mark) {
                list.insert(match is_definer {
                    true => format!("  {name} {verb} {function} in {owner}\n"),
                    false => format!("  {name} {verb} {function}, but {owner} uses variables\n"),
                });
            }
        }
    }
    let text = |list: BTreeSet<String>| list.into_iter().collect::<String>();
    if !on_stack.is_empty() {
        return Err(format!(
            "C passes arguments on the stack to functions that take them from variables:\n{}{DECLARE}",
            text(on_stack)
        ));
    }
    let mut warnings = Vec::new();
    if !without.is_empty() {
        warnings.push(format!(
            "C calls functions without the arguments that they take from variables:\n{}Their declaration needs all \
             parameters of the definition, and __reentrant only if the definition has it",
            text(without)
        ));
    }
    if !pointers.is_empty() {
        warnings.push(format!(
            "C takes the address of functions that take their arguments from variables, but a call through a pointer passes \
             them on the stack:\n{}Declare them as __reentrant",
            text(pointers)
        ));
    }
    Ok(warnings)
}

/// The same the other way round: `messages` of `ld.lld` about variables that a function does not have.
pub fn missing_variables(messages: &str) -> Option<String> {
    let missing = messages.lines().filter_map(|line| line.split_once("undefined symbol: ")).map(|(_, symbol)| symbol);
    let functions =
        missing.clone().filter_map(layout::function).filter(|f| !missing.clone().any(|symbol| symbol == *f));
    let functions = functions.collect::<BTreeSet<_>>();
    (!functions.is_empty()).then(|| {
        format!(
            "C passes arguments in variables to functions that do not have these, because they take them from the stack or \
             have fewer parameters: {}\n{DECLARE}",
            functions.into_iter().collect::<Vec<_>>().join(", ")
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elf::Section;

    /// Linked from `objects` with these sections.
    fn linked(objects: &[(&str, Facts)], sections: &[(&str, u32, u32)]) -> (Objects, Elf) {
        let section = |(name, address, size): &(&str, u32, u32)| Section {
            name: name.to_string(),
            address: *address,
            size: *size,
        };
        let sections = sections.iter().map(section).collect();
        let files = objects.iter().map(|(name, _)| name.to_string()).collect();
        let objects = objects.iter().map(|(name, facts)| (name.to_string(), Ok(facts.clone()))).collect();
        (Objects { objects }, Elf { files, sections, ..Elf::default() })
    }

    fn places(profile: &str, facts: Facts, bits: u32) -> Result<Places, String> {
        let (objects, elf) = linked(&[("a.rel", facts)], &[(BITS, 0, bits)]);
        objects.places(&elf, &Profile::parse(profile).unwrap(), &Wish::default())
    }

    #[test]
    fn a_program_without_sdcc_reserves_nothing() {
        assert_eq!(places("", Facts::default(), 0), Ok(Places::default()));
    }

    #[test]
    fn banks_variables_and_bits_reserve_internal_ram() {
        let facts = Facts { banks: vec![0, 1], internal: vec![Span::new(0x50, 0x52)], ..Facts::default() };
        let expected = Places { reserved: vec![Span::new(8, 16), Span::new(0x50, 0x52)], ..Places::default() };
        assert_eq!(places("", facts, 0), Ok(expected));

        // The bytes with bits are as high as they can be. That for registers is the first of them.
        let facts = Facts { bit_bank: true, internal: vec![Span::new(0x2f, 0x30)], ..Facts::default() };
        let reserved = vec![Span::new(0x2f, 0x30), Span::new(0x2c, 0x2f)];
        assert_eq!(
            places("", facts, 9),
            Ok(Places { reserved, bank: 0x2c, bits: Span::new(0x2d, 0x2f), ..Places::default() })
        );
    }

    /// An object with this many bytes in `OSEG`.
    fn overlay(name: &str, size: u32) -> Facts {
        let part = Part {
            section: format!(".mcs51.data1.bss.{name}.OSEG"),
            mark: format!("{MARK}{name}"),
            memory: Memory::Data,
            size,
            is_overlay: true,
            symbols: Vec::new(),
            variables: Vec::new(),
            outside: Vec::new(),
        };
        Facts { parts: vec![part], ..Facts::default() }
    }

    /// Those of a program with objects that have this many bytes in `OSEG`. The last one has a section that the linker
    /// has left out.
    fn overlays(sizes: &[u32], place: Option<usize>, taken: &[(Span, u32)]) -> Places {
        let names = ["a", "b", "c", "d"];
        let facts = names.iter().zip(sizes).map(|(name, size)| (*name, overlay(name, *size))).collect::<Vec<_>>();
        let (objects, mut elf) = linked(&facts, &[]);
        elf.symbols = facts[..facts.len() - 1].iter().map(|(name, _)| (format!("{MARK}{name}"), 0)).collect();
        let wish = Wish { place, taken: taken.into() };
        objects.places(&elf, &Profile::parse("").unwrap(), &wish).unwrap()
    }

    #[test]
    fn objects_share_the_place_of_the_largest() {
        let shared = |start, end| {
            let place = Span::new(start, end);
            let sections = ["a", "b"].map(|name| format!(".mcs51.data1.bss.{name}.OSEG")).into();
            Places { reserved: vec![place], overlay: Overlay::Shared(place, sections), ..Places::default() }
        };
        // The stack is in the last range. There these bytes cost no more than their number, and that is certain. Before it
        // they cost nothing if the other variables leave so many.
        let first = Span::new(0x08, 0x30);
        assert_eq!(overlays(&[5, 9, 30], Some(0), &[(first, 0x1f)]), shared(0x08, 0x11));
        assert_eq!(overlays(&[5, 9, 30], Some(1), &[(first, 0x1f)]), shared(0x48, 0x51));
        assert_eq!(overlays(&[5, 9, 30], Some(0), &[(first, 0x20)]), shared(0x48, 0x51));
        assert_eq!(overlays(&[5, 9, 30], Some(1), &[(first, 0x20)]), shared(0x08, 0x11));
        // Only the bytes below 80 have direct addresses.
        assert_eq!(overlays(&[5, 0x38, 30], Some(0), &[(first, 0)]), shared(0x48, 0x80));
        let apart = || Places { overlay: Overlay::Apart, ..Places::default() };
        assert_eq!(overlays(&[5, 0x39, 30], Some(0), &[]), apart());
        assert_eq!(overlays(&[5, 9, 30], Some(2), &[]), apart());
        assert_eq!(overlays(&[5, 9, 30], None, &[]), apart());
        // Nobody to share with.
        assert_eq!(overlays(&[5, 30], Some(0), &[]), apart());
        assert_eq!(overlays(&[30], Some(0), &[]), Places::default());
    }

    #[test]
    fn the_script_puts_shared_bytes_at_one_place() {
        let (objects, _) = linked(&[("a.rel", overlay("a", 5)), ("b.rel", overlay("b", 9))], &[]);
        let lines = |overlay| {
            let (_, sections) = objects.script(&Places { overlay, ..Places::default() });
            sections
                .lines()
                .filter(|line| line.contains("OSEG"))
                .map(|line| line.trim().to_string())
                .collect::<Vec<_>>()
        };
        // Without a place they cannot be too many for the memory, or for an address of one byte.
        assert_eq!(
            lines(Overlay::Open),
            [
                ".overlay.0 (INFO) : { *(.mcs51.data1.bss.a.OSEG) }",
                ".overlay.1 (INFO) : { *(.mcs51.data1.bss.b.OSEG) }"
            ]
        );
        let sections = ["a", "b"].map(|name| format!(".mcs51.data1.bss.{name}.OSEG")).into();
        assert_eq!(
            lines(Overlay::Shared(Span::new(0x48, 0x51), sections)),
            [".overlay.0 { *(.mcs51.data1.bss.a.OSEG) }", ".overlay.1 { *(.mcs51.data1.bss.b.OSEG) }"]
        );
        assert_eq!(lines(Overlay::Apart), [""; 0]);
    }

    #[test]
    fn internal_ram_that_the_profile_needs_itself_is_an_error() {
        let bank = Facts { banks: vec![3], ..Facts::default() };
        let problem = places("[iram]\nregisters = { first = 0x18, count = 8 }", bank, 0).unwrap_err();
        assert!(problem.starts_with("a.rel uses register bank 3, 0x0018 to 0x001f."), "{problem}");

        let fixed = |at| Facts { internal: vec![Span::new(at, at + 1)], ..Facts::default() };
        for (profile, at) in
            [("", 0x30), ("[stack]\nrange = [0xc0, 0xff]", 0xc0), ("[tasks.a]\nrange = [0x80, 0x8f]", 0x8f)]
        {
            let problem = places(profile, fixed(at), 0).unwrap_err();
            assert!(problem.contains("has the virtual registers or a stack at"), "{problem}");
        }

        let problem = places("[iram]\nranges = [[0x30, 0xff]]", Facts::default(), 1).unwrap_err();
        assert!(problem.starts_with("the bit variables need 1 bytes next to each other in 0x0020 to 0x002f"));
    }

    fn check(objects: &[(&str, Facts)], sections: &[(&str, u32, u32)]) -> Result<(), String> {
        let (objects, elf) = linked(objects, sections);
        objects.check(&elf, &Profile::parse("[code]\nranges = [[0, 0x7fff]]").unwrap()).map(drop)
    }

    /// An object that defines the functions and variables `symbols`, uses others, and does this with functions.
    fn code(name: &str, symbols: &[&str], uses: &[&str], functions: &[(&str, Use)]) -> Facts {
        let part = Part { memory: Memory::Code, is_overlay: false, ..overlay(name, 9).parts.remove(0) };
        let symbols = symbols.iter().map(|name| (0, name.to_string())).collect();
        Facts {
            parts: vec![Part { symbols, ..part }],
            uses: uses.iter().map(|name| name.to_string()).collect(),
            functions: functions.iter().map(|(name, how)| (0, name.to_string(), *how)).collect(),
            ..Facts::default()
        }
    }

    #[test]
    fn a_function_gets_its_arguments_where_it_takes_them_from() {
        let check = |objects: &[(&str, Facts)], left_out: &str| {
            let (objects, mut elf) = linked(objects, &[]);
            let marks = ["a", "b", "c"].into_iter().filter(|name| *name != left_out);
            elf.symbols = marks.map(|name| (format!("{MARK}{name}"), 0)).collect();
            let calls = |message: String| message.lines().filter(|line| line.starts_with(' ')).collect::<String>();
            objects
                .check(&elf, &Profile::default())
                .map(|warnings| warnings.into_iter().map(calls).collect())
                .map_err(calls)
        };
        let caller = code("a", &[], &["_f"], &[("_f", Use::Call(true))]);
        let fixed = code("b", &["_f", "_f_PARM_2"], &[], &[]);
        let other = code("c", &[], &["_f", "_f_PARM_2"], &[]);
        assert_eq!(check(&[("a", caller.clone()), ("b", fixed.clone())], ""), Err("  a calls _f in b".into()));
        assert_eq!(check(&[("a", caller.clone()), ("b", fixed.clone())], "a"), Ok(vec![]));
        assert_eq!(check(&[("a", caller.clone()), ("b", code("b", &["_f"], &[], &[]))], ""), Ok(vec![]));
        // The function is in Rust.
        assert_eq!(check(&[("a", caller.clone())], ""), Ok(vec![]));
        assert_eq!(
            check(&[("a", caller.clone()), ("c", other.clone())], ""),
            Err("  a calls _f, but c uses variables".into())
        );
        // `ld.lld` looks for its variables in code that is left out, too. For a function in C they are a missing symbol then.
        assert!(check(&[("a", caller.clone()), ("c", other.clone())], "c").is_err());
        assert_eq!(check(&[("a", caller), ("b", code("b", &["_f"], &[], &[])), ("c", other)], "c"), Ok(vec![]));

        let bare = code("a", &[], &["_f"], &[("_f", Use::Call(false))]);
        assert_eq!(check(&[("a", bare.clone()), ("b", fixed.clone())], ""), Ok(vec!["  a calls _f in b".into()]));
        assert_eq!(check(&[("a", bare.clone()), ("b", fixed.clone())], "a"), Ok(vec![]));
        assert_eq!(check(&[("a", bare), ("b", code("b", &["_f"], &[], &[]))], ""), Ok(vec![]));
        // The compiler passes the value to `_gptrput` in A.
        let support = [
            ("a", code("a", &[], &["__f"], &[("__f", Use::Call(false))])),
            ("b", code("b", &["__f", "__f_PARM_2"], &[], &[])),
        ];
        assert_eq!(check(&support, ""), Ok(vec![]));
        let pointer = code("a", &[], &["_f", "_f_PARM_2"], &[("_f", Use::Address), ("_f", Use::Call(false))]);
        assert_eq!(check(&[("a", pointer.clone()), ("b", fixed.clone())], ""), Ok(vec!["  a uses _f in b".into()]));
        assert_eq!(check(&[("a", pointer), ("b", code("b", &["_f"], &[], &[]))], ""), Ok(vec![]));
        // It uses the variables, so the bytes on the stack are something else.
        let both = code("a", &[], &["_f", "_f_PARM_2"], &[("_f", Use::Call(true))]);
        assert_eq!(check(&[("a", both), ("b", fixed)], ""), Ok(vec![]));
    }

    #[test]
    fn missing_variables_belong_to_a_function() {
        let functions = |symbols: &[&str]| {
            let line = |symbol: &&str| format!("ld.lld: error: undefined symbol: {symbol}\n>>> referenced by a.rel\n");
            let message = missing_variables(&symbols.iter().map(line).collect::<String>())?;
            Some(message.lines().next()?.rsplit(": ").next()?.to_string())
        };
        assert_eq!(functions(&["_f_PARM_2", "_f_PARM_3", "_g_PARM_2"]), Some("_f, _g".into()));
        assert_eq!(functions(&["_x"]), None);
        // The function itself is missing.
        assert_eq!(functions(&["_f_PARM_2", "_f"]), None);
    }

    #[test]
    fn a_number_that_an_object_uses_is_the_same_in_all() {
        let number = |value| Facts { numbers: vec![("_x".into(), value)], ..Facts::default() };
        let mut objects = vec![("a.rel", number(1)), ("b.rel", number(2))];
        assert_eq!(check(&objects, &[]), Ok(()));
        objects.push(("c.rel", Facts { uses: vec!["_x".into()], ..Facts::default() }));
        assert_eq!(check(&objects, &[]), Err("_x is 0x1 in a.rel, but 0x2 in b.rel".into()));
    }

    #[test]
    fn a_fixed_place_is_free_and_within_the_memory() {
        let variable = Facts { external: vec![Span::new(0x100, 0x102)], ..Facts::default() };
        assert_eq!(check(&[("a.rel", variable.clone())], &[(BSS, 1, 0xff)]), Ok(()));
        let problem = check(&[("a.rel", variable)], &[(BSS, 1, 0x100)]).unwrap_err();
        assert!(problem.starts_with("a.rel has a variable at 0x0100 to 0x0101 in XDATA"), "{problem}");

        let code = |at| Facts { code: vec![("s".into(), Span::new(at, at + 2))], ..Facts::default() };
        assert_eq!(check(&[("a.rel", code(0x7ffe))], &[]), Ok(()));
        let problem = check(&[("a.rel", code(0x7fff))], &[]).unwrap_err();
        assert!(problem.starts_with("a.rel has CODE at 0x7fff to 0x8000, which is not within"), "{problem}");
    }

    #[test]
    fn a_member_that_cannot_be_converted_matters_only_if_it_is_linked() {
        let (mut objects, mut elf) = linked(&[], &[]);
        objects.objects.insert("a.lib(b.rel)".into(), Err("a.lib(b.rel):7: it is not supported".into()));
        assert_eq!(objects.check(&elf, &Profile::parse("").unwrap()), Ok(vec![]));
        elf.files.push("a.lib(b.rel)".into());
        let problem = "a.lib(b.rel):7: it is not supported";
        assert_eq!(objects.check(&elf, &Profile::parse("").unwrap()), Err(problem.into()));
    }

    /// An object with a byte at the fixed `address` in CODE.
    fn fixed(address: u32) -> Vec<u8> {
        let area = format!("A CABS size 1 flags 28 addr {address:X}\nT 00 {:02X} 00 01\n", address >> 8);
        format!("XH3\nH 1 areas 0 global symbols\n{area}R 00 00 00 00\n").into_bytes()
    }

    #[test]
    fn each_object_on_the_command_line_is_converted_once() {
        let folder = std::env::temp_dir().join(format!("mcs51-ld-test-{}", std::process::id()));
        fs::create_dir_all(folder.join("lib")).unwrap();
        let path = |name: &str| folder.join(name).display().to_string();
        let member = |address| Member { name: "a.rel".into(), contents: fixed(address) };
        fs::write(path("a.rel"), fixed(0x100)).unwrap();
        fs::write(path("lib/one.lib"), archive::write(&[member(0x200), member(0x300)])).unwrap();
        fs::write(path("lib/libone.a"), archive::write(&[member(0x400)])).unwrap();
        fs::write(path("other.a"), archive::write(&[Member { name: "b.o".into(), contents: b"\x7fELF" }])).unwrap();

        let l = format!("-L{}", path("lib"));
        let args =
            [&*path("a.rel"), &*l, "-l", "one", "-l:one.lib", "-lone", "-l:one.lib", "-lnone", &*path("other.a")];
        let mut converted = args.map(String::from).to_vec();
        let objects = Objects::convert(&mut converted, &folder.join("out"));
        let objects = objects.unwrap().objects;
        fs::remove_dir_all(&folder).unwrap();

        let (one, two) = (path("out/1-libone.a"), path("out/2-one.a"));
        assert_eq!(converted, [&*path("out/0-a.o"), &*l, &*one, &*two, &*one, &*two, "-lnone", &*path("other.a")]);
        let mut places = objects.into_values().map(|facts| facts.unwrap().code[0].clone()).collect::<Vec<_>>();
        places.sort_by(|a, b| a.0.cmp(&b.0));
        let expected = [0x100, 0x400, 0x200, 0x300].iter().zip(0..);
        let place = |(at, i): (&u32, usize)| (format!(".mcs51.code.at.{i}.0"), Span::new(*at, at + 1));
        assert_eq!(places, expected.map(place).collect::<Vec<_>>());
    }

    /// Without SDCC there is nothing to test.
    #[test]
    fn the_libraries_of_sdcc_can_be_converted() {
        for folder in ["small", "medium", "large", "small-stack-auto", "large-stack-auto"] {
            let mut objects = Objects::default();
            for file in fs::read_dir(format!("/usr/share/sdcc/lib/{folder}")).into_iter().flatten().flatten() {
                for member in archive::read(&fs::read(file.path()).unwrap()).unwrap_or_default() {
                    let name = format!("{}({})", file.path().display(), member.name);
                    drop(objects.object(name, member.contents).unwrap());
                }
            }
            // The startup code, which this linker replaces, and variables in PDATA.
            let is_known = |problem: &String| {
                problem.contains("(crt")
                    || problem.contains("(_startup.rel)")
                    || folder == "medium" && problem.contains("PSEG")
            };
            let mut problems = objects.objects.values().filter_map(|object| object.as_ref().err());
            assert_eq!(problems.find(|problem| !is_known(problem)), None);
        }
    }
}
