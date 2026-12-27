//! An object file of SDCC as an ELF file for `ld.lld`. `docs/sdcc.md` says what becomes of each area.

use super::calls;
use super::elf::{self, ALLOC, EXECUTE, NOBITS, PROGBITS, WRITE};
use super::layout::function;
use super::rel::{Area, Field, Memory, Module, Place, Problem, Relocation, Symbol, Target};
use crate::profile::Span;
use std::collections::{BTreeSet, HashSet};

#[derive(Default)]
pub struct Object {
    pub sections: Vec<elf::Section>,
    pub symbols: Vec<elf::Symbol>,
    /// The settings that its code depends on, for `ld.lld`.
    pub flags: u32,
    pub facts: Facts,
}

/// What the linker has to know about an object beside its sections and symbols.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// The register banks in use.
    pub banks: Vec<u32>,
    /// It uses the byte that all objects of SDCC share for bits in registers.
    pub bit_bank: bool,
    /// Variables at fixed addresses, those that the file gives a size.
    pub internal: Vec<Span>,
    pub external: Vec<Span>,
    /// Sections with a fixed place in CODE.
    pub code: Vec<(String, Span)>,
    /// Symbols that are a number.
    pub numbers: Vec<(String, u32)>,
    /// Symbols of other objects that it uses.
    pub uses: Vec<String>,
    /// It comes from a C compiler, not from an assembler.
    pub is_c: bool,
    /// The sections, in the order of the ELF file.
    pub parts: Vec<Part>,
    /// What C does with functions, and with other symbols: the index of the section that does it, and the name.
    pub functions: Vec<(usize, String, Use)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Use {
    /// A call or a jump, and whether it has arguments on the stack.
    Call(bool),
    /// The address, for a pointer.
    Address,
}

impl Facts {
    /// The functions that take arguments from variables, says this object: it defines these variables or uses them.
    pub fn with_variables(&self) -> BTreeSet<&str> {
        let symbols = self.parts.iter().flat_map(|part| part.symbols.iter().map(|(_, name)| name));
        symbols.chain(&self.uses).filter_map(|name| function(name)).collect()
    }

    /// The functions that other objects can call.
    pub fn defined_functions(&self) -> impl Iterator<Item = &str> {
        let code = self.parts.iter().filter(|part| part.memory == Memory::Code);
        code.flat_map(|part| part.symbols.iter().map(|(_, name)| &**name))
    }
}

/// What the file says about the variables in a section and in its code.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// The name of the section.
    pub section: String,
    /// The symbol at its beginning.
    pub mark: String,
    pub memory: Memory,
    pub size: u32,
    /// Functions that do not call each other have their parameters and locals at the same places.
    pub is_overlay: bool,
    /// The symbols that other objects can use.
    pub symbols: Vec<(u32, String)>,
    /// Where the address of a variable of this object is, or a half of it: the part with the variable, and its place there.
    pub variables: Vec<(u32, usize, u32)>,
    /// The same for a symbol of another object.
    pub outside: Vec<(u32, String)>,
}

impl Part {
    /// Parameters and locals of functions that call no others, says the compiler. Those of all objects can be at one place.
    pub fn is_shared(&self) -> bool {
        self.is_overlay && self.memory == Memory::Data
    }
}

/// Symbols for the shared byte: its address, and that of its first bit.
pub const BIT_BANK: &str = "__mcs51_bit_bank";
pub const BIT_BANK_BITS: &str = "__mcs51_bit_bank_bits";

/// The names of the symbols at the beginning of each section begin with this.
pub const MARK: &str = "__mcs51_sdcc_";

/// `file` is what messages call the object, and `number` tells it from all others.
pub fn convert(module: &Module, file: &str, number: usize) -> Result<Object, Problem> {
    // It becomes a part of the names of sections. Assembly need not have one.
    let name = if module.name.is_empty() { "asm" } else { &module.name };
    let name = name.replace(|c: char| !c.is_ascii_alphanumeric(), "_");
    let mut converter = Converter { module, name, number, facts: Facts::default(), pieces: vec![], has_main: false };
    let flags = converter.options()?;
    converter.facts.is_c = flags != 0;
    for (index, area) in module.areas.iter().enumerate() {
        converter.area(index).map_err(|text| Problem { line: area.line, text })?;
    }
    let table = converter.symbols(file)?;
    converter.facts.parts = (0..converter.pieces.len()).map(|index| converter.part(index)).collect();
    if converter.facts.is_c {
        converter.facts.functions = (0..converter.pieces.len()).flat_map(|index| converter.functions(index)).collect();
    }
    let pieces = converter.pieces.iter();
    let sections = pieces.map(|piece| converter.section(piece, &table)).collect::<Result<Vec<_>, _>>()?;
    Ok(Object { sections, symbols: table.symbols, flags, facts: converter.facts })
}

/// A stand-in for an object that cannot be converted. It has the same symbols, so that the linked program shows whether
/// it needs the object.
pub fn placeholder(module: &Module, file: &str) -> Object {
    let defined = module.symbols.iter().filter(|s| s.place != Place::Outside);
    let symbols = defined.map(|s| elf::Symbol::number(&s.name, 0));
    Object { symbols: [elf::Symbol::file(file)].into_iter().chain(symbols).collect(), ..Object::default() }
}

struct Converter<'a> {
    module: &'a Module,
    name: String,
    number: usize,
    facts: Facts,
    pieces: Vec<Piece>,
    /// SDCC puts the vectors and a part of its startup code into the object with the function `main`.
    has_main: bool,
}

/// A part of an area that becomes a section.
struct Piece {
    area: usize,
    /// The area with the bytes: the initial values of variables have one of their own.
    contents: usize,
    /// Offsets in the area.
    range: Span,
    name: String,
    kind: u32,
    flags: u32,
    align: u32,
}

/// The symbols of the ELF file.
struct Table {
    symbols: Vec<elf::Symbol>,
    /// The index in `symbols` for that in the module. `None` for a symbol without a place in the image.
    by_index: Vec<Option<usize>>,
    /// The index of the two symbols for the shared byte.
    bit_bank: usize,
}

/// What a relocation refers to.
enum Goal {
    /// A symbol of the ELF file, and what to add to its value.
    Symbol(usize, i32),
    Number(i32),
}

/// Where SDCC puts the vector of interrupt 0, and how far apart they are.
const FIRST_VECTOR: u32 = 3;
const VECTOR_STEP: u32 = 8;

const LJMP: u8 = 0x02;
const LCALL: u8 = 0x12;
const RETI: u8 = 0x32;
const MOV_DPTR: u8 = 0x90;

impl Converter<'_> {
    /// The memory model as a setting for `ld.lld`. Assembly has 0, as it does not depend on it.
    fn options(&self) -> Result<u32, Problem> {
        let (line, options) = &self.module.options;
        let mut options = options.split_whitespace();
        let model = match options.clone().find_map(|option| option.strip_prefix("--model-")) {
            Some("small") => elf::MODEL_SMALL,
            Some("medium") => elf::MODEL_MEDIUM,
            Some("large") => elf::MODEL_LARGE,
            _ => 0,
        };
        let is_other_chip = |option: &str| option.starts_with("-m") && option != "-mmcs51";
        match options.find(|option| matches!(*option, "--model-huge" | "--xstack") || is_other_chip(option)) {
            Some(option) => Err(Problem { line: *line, text: format!("{option} is not supported") }),
            None => Ok(model),
        }
    }

    /// Finds the sections for an area, or what else becomes of it.
    fn area(&mut self, index: usize) -> Result<(), String> {
        let area = &self.module.areas[index];
        let is_here = |s: &Symbol| matches!(s.place, Place::Area(area, _) if area == index) && !is_debug(s);
        if area.size == 0 && !self.module.symbols.iter().any(is_here) {
            return Ok(());
        }
        let name = &*area.name;
        let unsupported = |why: &str| Err(format!("the area {name} ({} bytes) is not supported: {why}", area.size));

        if let Some(address) = area.address {
            let place = Span::new(address, address + area.size);
            match area.memory {
                Memory::Data => self.facts.internal.push(place),
                Memory::Xdata => self.facts.external.push(place),
                Memory::Code => {
                    let section = format!(".mcs51.code.at.{}.{index}", self.number);
                    self.facts.code.push((section.clone(), place));
                    self.piece(index, section, PROGBITS, ALLOC | EXECUTE);
                }
                Memory::Bit | Memory::Pdata => return unsupported("this memory has no fixed addresses"),
            }
            return Ok(());
        }

        let section = |prefix: &str| format!("{prefix}.{}.{name}", self.name);
        let values_differ = "XISEG and XINIT, its initial values, differ in size";
        match (area.memory, name) {
            (Memory::Data, "BIT_BANK") => self.facts.bit_bank = true,
            // The place of the stack comes from the profile.
            (Memory::Data, "SSEG") => {}
            (Memory::Data, "_CODE") => return unsupported("the source has no .area for these bytes"),
            (Memory::Data, _) if name.starts_with("REG_BANK_") => match name["REG_BANK_".len()..].parse() {
                Ok(bank @ 0..=3) if area.size <= 8 => self.facts.banks.push(bank),
                _ => return unsupported("this is no register bank of an 8051"),
            },
            // The linker script tells those of the objects apart, and names of modules can be the same.
            (Memory::Data, "OSEG") => {
                self.ram(index, format!("{}.{}", section(".mcs51.data1.bss"), self.number));
            }
            _ if area.overlay => return unsupported("it shares its place with the same area of other objects"),
            (Memory::Data, "ISEG") => self.ram(index, section(".mcs51.data2.bss")),
            (Memory::Data, _) => self.ram(index, section(".mcs51.data1.bss")),
            (Memory::Bit, _) => self.ram(index, section(".mcs51.bit.bss")),
            (Memory::Pdata, _) => return unsupported("the startup code does not set the page of PDATA"),
            (Memory::Xdata, "XISEG") => {
                self.piece(index, section(".mcs51.xdata.init"), PROGBITS, ALLOC | WRITE);
                let contents = self.same_size("XINIT", area).ok_or(values_differ)?;
                self.pieces.last_mut().expect("just added").contents = contents;
            }
            (Memory::Xdata, _) => self.ram(index, section(".mcs51.xdata.bss")),
            (Memory::Code, "XINIT") => drop(self.same_size("XISEG", area).ok_or(values_differ)?),
            (Memory::Code, "CONST") => self.piece(index, section(".mcs51.code.rodata"), PROGBITS, ALLOC),
            (Memory::Code, "GSINIT") => {
                self.piece(index, section(".mcs51.start.init"), PROGBITS, ALLOC | EXECUTE);
            }
            (Memory::Code, "HOME") if self.jump(area, 0).as_deref() == Some("__sdcc_gsinit_startup") => {
                self.vectors(index)?;
            }
            (Memory::Code, "GSFINAL")
                if area.size == 3 && self.jump(area, 0).as_deref() == Some("__sdcc_program_startup") => {}
            (Memory::Code, _) if name.starts_with("GSINIT") || name == "GSFINAL" => {
                return unsupported("it is a part of the startup code of SDCC, which this toolchain replaces");
            }
            // From assembly, for a handler in an object without `main`.
            (Memory::Code, _) if name.starts_with(".mcs51.vector.") => {
                self.piece(index, name.into(), PROGBITS, ALLOC | EXECUTE);
            }
            (Memory::Code, _) => self.piece(index, section(".text"), PROGBITS, ALLOC | EXECUTE),
        }
        Ok(())
    }

    fn piece(&mut self, area: usize, name: String, kind: u32, flags: u32) {
        let range = Span::new(0, self.module.areas[area].size);
        self.pieces.push(Piece { area, contents: area, range, name, kind, flags, align: 1 });
    }

    fn ram(&mut self, area: usize, name: String) {
        self.piece(area, name, NOBITS, ALLOC | WRITE);
    }

    fn same_size(&self, name: &str, other: &Area) -> Option<usize> {
        self.module.areas.iter().position(|a| a.name == name && a.size == other.size)
    }

    /// The symbol where the `ljmp` at `offset` goes, or an empty name for a place without one. `None` if there is
    /// something else.
    fn jump(&self, area: &Area, offset: u32) -> Option<String> {
        if *area.bytes.get(offset as usize)? != Some(LJMP) {
            return None;
        }
        let place = area.relocations.iter().find(|r| r.offset == offset + 1 && r.field == Field::Word)?;
        let symbols = &self.module.symbols;
        let symbol = match place.target {
            Target::Area(area) => {
                symbols.iter().find(|s| s.place == Place::Area(area, place.addend as u32) && !is_debug(s))
            }
            Target::Symbol(symbol) => Some(&symbols[symbol]),
        };
        Some(symbol.map_or(String::new(), |s| s.name.clone()))
    }

    /// The object with `main` begins with a jump to the startup code and 8 bytes for each interrupt: a jump to the
    /// handler, or `reti` if there is none. Each handler becomes a vector like those of the compiler.
    fn vectors(&mut self, index: usize) -> Result<(), String> {
        let area = &self.module.areas[index];
        let mut add = |range, name, align| {
            let (area, contents, kind, flags) = (index, index, PROGBITS, ALLOC | EXECUTE);
            self.pieces.push(Piece { area, contents, range, name, kind, flags, align });
        };
        let mut end = FIRST_VECTOR;
        for (number, offset) in (FIRST_VECTOR..area.size).step_by(VECTOR_STEP as usize).enumerate() {
            let has_relocation = area.relocations.iter().any(|r| r.offset == offset + 1 && r.field == Field::Word);
            match area.bytes[offset as usize] {
                Some(LJMP) if has_relocation => {
                    end = offset + 3;
                    add(Span::new(offset, end), format!(".mcs51.vector.{number}"), 1);
                }
                Some(RETI) => end = offset + 1,
                _ => break,
            }
        }
        // The functions behind the vectors begin at a multiple of 8: a handler that interrupts one goes back to the start
        // of the 8 bytes.
        let rest = end.next_multiple_of(VECTOR_STEP).min(area.size);
        if area.bytes[end as usize..rest as usize].iter().any(Option::is_some) {
            return Err("the vectors in the area HOME are not as SDCC 4.5.0 writes them".into());
        }
        if rest < area.size {
            add(Span::new(rest, area.size), format!(".text.{}.HOME", self.name), VECTOR_STEP);
        }
        self.has_main = true;
        Ok(())
    }

    /// The section that has the place `offset` of an area, and the place in the section.
    fn find(&self, area: usize, offset: u32) -> Option<(usize, u32)> {
        let offset = offset.checked_sub(self.module.areas[area].address.unwrap_or(0))?;
        // The end of an area is a place too.
        let holds = |p: &&Piece| p.area == area && p.range.start <= offset && offset <= p.range.end;
        let section = self.pieces.iter().rposition(|p| holds(&p))?;
        Some((section, offset - self.pieces[section].range.start))
    }

    /// Bytes from `at` in a section to the next symbol or to the end. The file does not say how large a symbol is.
    fn size(&self, section: usize, at: u32) -> u32 {
        let places = self.module.symbols.iter().filter(|s| !is_debug(s)).filter_map(|s| match s.place {
            Place::Area(area, offset) => self.find(area, offset).filter(|place| place.0 == section),
            _ => None,
        });
        let next = places.map(|(_, place)| place).filter(|place| *place > at).min();
        let range = self.pieces[section].range;
        next.unwrap_or(range.end - range.start) - at
    }

    fn symbols(&mut self, file: &str) -> Result<Table, Problem> {
        let mut symbols = vec![elf::Symbol::file(file)];
        symbols.extend((0..self.pieces.len()).map(elf::Symbol::section));
        symbols.extend((0..self.pieces.len()).map(|section| elf::Symbol::mark(&self.mark(section), section)));
        let mut by_index = Vec::new();
        let defined = |this: &Self, name: &str, section: usize, at| {
            let is_function = this.pieces[section].flags & EXECUTE != 0;
            elf::Symbol::defined(name, section, is_function, at, this.size(section, at))
        };
        for (index, symbol) in self.module.symbols.iter().enumerate() {
            let name = &*symbol.name;
            let place = match symbol.place {
                Place::Area(area, address) => self.find(area, address).ok_or(self.module.areas[area].address),
                _ => Err(None),
            };
            let entry = match (symbol.place, place) {
                _ if name == ".__.ABS." || is_debug(symbol) => None,
                (Place::Outside, _) => {
                    let mut pieces = self.pieces.iter();
                    let is_used = pieces.any(|p| self.relocations(p).any(|r| r.target == Target::Symbol(index)));
                    if is_used {
                        self.facts.uses.push(name.into());
                    }
                    // Those that come with `main` only pull the startup code of SDCC out of its library.
                    (is_used || !self.has_main).then(|| elf::Symbol::outside(name))
                }
                (_, Ok((section, at))) => {
                    if name == "___sdcc_external_startup" {
                        let text = "the startup code of this toolchain does not call __sdcc_external_startup".into();
                        return Err(Problem { line: symbol.line, text });
                    }
                    Some(defined(self, name, section, at))
                }
                (Place::Number(value) | Place::Area(_, value), Err(address)) => {
                    let is_number = address.is_some() || matches!(symbol.place, Place::Number(_));
                    is_number.then(|| {
                        self.facts.numbers.push((name.into(), value));
                        elf::Symbol::number(name, value)
                    })
                }
            };
            by_index.push(entry.is_some().then_some(symbols.len()));
            symbols.extend(entry);
        }
        let bit_bank = symbols.len();
        if self.facts.bit_bank {
            symbols.extend([BIT_BANK, BIT_BANK_BITS].map(elf::Symbol::outside));
        }
        Ok(Table { symbols, by_index, bit_bank })
    }

    /// The name of a symbol that no other object has.
    fn mark(&self, section: usize) -> String {
        format!("{MARK}{}_{section}", self.number)
    }

    fn part(&self, index: usize) -> Part {
        let piece = &self.pieces[index];
        let area = &self.module.areas[piece.area];
        // Two symbols are the same place: `main` and `_main`.
        let symbols = self.module.symbols.iter().filter(|s| !is_debug(s)).filter_map(|s| match s.place {
            Place::Area(area, address) => {
                let (_, at) = self.find(area, address).filter(|(section, _)| *section == index)?;
                Some((at, s.name.clone()))
            }
            _ => None,
        });
        let mut outside = Vec::new();
        let variables = self.relocations(piece).flat_map(|relocation| {
            let (area, offset) = match relocation.target {
                Target::Area(area) => (area, 0),
                Target::Symbol(symbol) => match &self.module.symbols[symbol] {
                    Symbol { place: Place::Area(area, offset), .. } => (*area, *offset as i32),
                    Symbol { place: Place::Outside, name, .. } => {
                        outside.push((relocation.offset - piece.range.start, name.clone()));
                        return None;
                    }
                    _ => return None,
                },
            };
            let (section, at) = self.find(area, u32::try_from(offset + relocation.addend).ok()?)?;
            let is_ram = self.pieces[section].flags & EXECUTE == 0;
            is_ram.then_some((relocation.offset - piece.range.start, section, at))
        });
        Part {
            section: piece.name.clone(),
            mark: self.mark(index),
            memory: area.memory,
            size: piece.range.end - piece.range.start,
            is_overlay: area.overlay,
            symbols: symbols.collect(),
            variables: variables.collect(),
            outside,
        }
    }

    /// What a section does with functions, and its index.
    fn functions(&self, index: usize) -> Vec<(usize, String, Use)> {
        let piece = &self.pieces[index];
        let has_code = piece.flags & EXECUTE != 0;
        let range = piece.range.start as usize..piece.range.end as usize;
        let bytes = self.module.areas[piece.contents].bytes[range].iter().map(|b| b.unwrap_or(0)).collect::<Vec<_>>();
        // These two are registers for the compiler, and functions save them as such.
        let variables = self.relocations(piece).filter(|r| match r.target {
            Target::Area(area) => self.module.areas[area].name != "BIT_BANK",
            Target::Symbol(symbol) => self.module.symbols[symbol].name != "_bp",
        });
        let variables = variables.map(|r| r.offset - piece.range.start).collect::<HashSet<_>>();
        let on_stack = match has_code {
            true => calls::with_arguments_on_the_stack(&bytes, |at| variables.contains(&at)),
            false => BTreeSet::new(),
        };
        let banked = self.relocations(piece).filter(|r| match r.target {
            Target::Area(_) => false,
            Target::Symbol(symbol) => self.module.symbols[symbol].name == "__sdcc_banked_call",
        });
        let banked = banked.map(|r| r.offset - piece.range.start).collect::<HashSet<_>>();
        let functions = self.relocations(piece).filter_map(|relocation| {
            let at = relocation.offset - piece.range.start;
            let before = at.checked_sub(1).map(|before| bytes[before as usize]);
            let call = match relocation.field {
                Field::Word if has_code && matches!(before, Some(LJMP | LCALL)) => Some(at),
                Field::Jump11 => Some(at),
                // `mov r0,#_f`, `mov r1,#(_f >> 8)`, `mov r2,#(_f >> 16)`, `lcall __sdcc_banked_call`. The last byte is 0.
                _ => [at + 6, at + 4].into_iter().find(|call| banked.contains(call)),
            };
            let how = call.map_or(Use::Address, |call| Use::Call(on_stack.contains(&call)));
            let symbol = match relocation.target {
                Target::Symbol(symbol) => &self.module.symbols[symbol],
                Target::Area(area) => {
                    let place = Place::Area(area, u32::try_from(relocation.addend).ok()?);
                    self.module.symbols.iter().find(|symbol| symbol.place == place && !is_debug(symbol))?
                }
            };
            Some((index, symbol.name.clone(), how))
        });
        functions.collect()
    }

    fn relocations(&self, piece: &Piece) -> impl Iterator<Item = &Relocation> {
        let range = piece.range;
        let all = self.module.areas[piece.contents].relocations.iter();
        all.filter(move |r| (range.start..range.end).contains(&r.offset))
    }

    fn section(&self, piece: &Piece, table: &Table) -> Result<elf::Section, Problem> {
        let source = &self.module.areas[piece.contents];
        let Span { start, end } = piece.range;
        let mut bytes = source.bytes[start as usize..end as usize].iter().map(|b| b.unwrap_or(0)).collect::<Vec<_>>();
        if piece.kind == NOBITS {
            if source.bytes.iter().any(Option::is_some) {
                let text = format!("the area {} has contents, but is in RAM", source.name);
                return Err(Problem { line: source.line, text });
            }
            bytes.clear();
        }
        let mut relocations = Vec::new();
        for relocation in self.relocations(piece) {
            let problem = |text| Problem { line: relocation.line, text };
            let at = relocation.offset - start;
            let goal = self.goal(relocation, table).map_err(problem)?;
            // Constants have no instructions.
            let before =
                if piece.flags & EXECUTE == 0 { 0 } else { at.checked_sub(1).map_or(0, |i| bytes[i as usize]) };
            match goal {
                Goal::Symbol(symbol, addend) => {
                    let entry = |offset, kind, addend| elf::Relocation { offset, kind, symbol, addend };
                    match relocation.field {
                        // `ld.lld` tells calls from other uses of an address, and only the opcode shows it here.
                        Field::Word if before == MOV_DPTR => relocations.push(entry(at, elf::R_DPTR16, addend)),
                        Field::Word if matches!(before, LJMP | LCALL) => {
                            relocations.push(entry(at, elf::R_16_BE, addend));
                        }
                        Field::Word => {
                            relocations.extend([entry(at, elf::R_HI8, addend), entry(at + 1, elf::R_LO8, addend)]);
                        }
                        Field::Jump11 => relocations.push(entry(at, elf::R_11, addend)),
                        Field::Low => relocations.push(entry(at, elf::R_LO8, addend)),
                        Field::High => relocations.push(entry(at, elf::R_HI8, addend)),
                        Field::Direct | Field::BitOf(_) => relocations.push(entry(at, elf::R_8, addend)),
                        // From the byte itself, not from the next one.
                        Field::Relative => relocations.push(entry(at, elf::R_PCREL8, addend - 1)),
                    }
                }
                Goal::Number(value) => {
                    let place = &mut bytes[at as usize..];
                    let [high, low] = (value as u16).to_be_bytes();
                    match relocation.field {
                        Field::Word => place[..2].copy_from_slice(&[high, low]),
                        Field::Low => place[0] = low,
                        Field::High => place[0] = high,
                        Field::Direct | Field::BitOf(_) if high == 0 => place[0] = low,
                        _ => return Err(problem(format!("the instruction cannot reach {value:#x}"))),
                    }
                }
            }
        }
        let Piece { name, kind, flags, align, .. } = piece;
        Ok(elf::Section {
            name: name.clone(),
            kind: *kind,
            flags: *flags,
            align: *align,
            size: end - start,
            bytes,
            relocations,
        })
    }

    fn goal(&self, relocation: &Relocation, table: &Table) -> Result<Goal, String> {
        let addend = relocation.addend;
        let goal = match relocation.target {
            Target::Symbol(index) => {
                let name = &self.module.symbols[index].name;
                let symbol = table.by_index[index].ok_or_else(|| format!("{name} has no place in the image"))?;
                Goal::Symbol(symbol, addend)
            }
            Target::Area(index) => {
                let area = &self.module.areas[index];
                if area.name == "BIT_BANK" {
                    return Ok(match relocation.field {
                        Field::BitOf(bit) => Goal::Symbol(table.bit_bank + 1, 8 * addend + i32::from(bit)),
                        _ => Goal::Symbol(table.bit_bank, addend),
                    });
                }
                // Code may calculate with a place before or behind the area.
                let whole = |p: &Piece| p.area == index && p.range.end - p.range.start == area.size;
                let sole = || self.pieces.iter().position(whole);
                match u32::try_from(addend).ok().and_then(|offset| self.find(index, offset)) {
                    Some((section, at)) => Goal::Symbol(1 + section, at as i32),
                    // The assembler has done the sum already. It takes a plain number for a place in `_CODE`.
                    None if area.address.is_some() || area.name == "_CODE" => Goal::Number(addend),
                    None => match sole() {
                        Some(section) => Goal::Symbol(1 + section, addend),
                        None => return Err(format!("the area {} has no place in the image", area.name)),
                    },
                }
            }
        };
        match (relocation.field, goal) {
            (Field::BitOf(bit), Goal::Number(byte)) => match byte {
                0x20..0x30 => Ok(Goal::Number((byte - 0x20) * 8 + i32::from(bit))),
                0x80..0x100 if byte % 8 == 0 => Ok(Goal::Number(byte + i32::from(bit))),
                _ => Err(format!("the byte at {byte:#x} has no bits with an address")),
            },
            (Field::BitOf(_), _) => Err("a bit of a variable without a fixed address is not supported".into()),
            (_, goal) => Ok(goal),
        }
    }
}

/// `sdcc --debug` describes the source in symbols such as `G$main$0$0`. No name in C has this character.
fn is_debug(symbol: &Symbol) -> bool {
    symbol.name.contains('$')
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A module of `areas` and `symbols`. The `lines` follow the areas; each symbol with a place is in one of these.
    fn module(symbols: &[&str], areas: &[&str], lines: &[&str]) -> Module {
        let count = symbols.len() + areas.iter().flat_map(|a| a.lines()).filter(|l| l.starts_with('S')).count();
        let head = format!("XH3\nH {:X} areas {count:X} global symbols\nM a-b\nO -mmcs51 --model-small", areas.len());
        let text = [&[&*head], symbols, areas, lines, &[""]].concat().join("\n");
        Module::parse(&text).unwrap()
    }

    fn converted(symbols: &[&str], areas: &[&str], lines: &[&str]) -> Object {
        convert(&module(symbols, areas, lines), "a.rel", 7).unwrap()
    }

    fn problem(areas: &[&str], lines: &[&str]) -> String {
        convert(&module(&[], areas, lines), "a.rel", 7).err().unwrap().to_string()
    }

    /// The name of the symbol, or of the section that it stands for.
    fn target<'a>(object: &'a Object, relocation: &elf::Relocation) -> &'a str {
        let symbols = (0..object.sections.len()).map(elf::Symbol::section).collect::<Vec<_>>();
        let symbol = &object.symbols[relocation.symbol];
        let section = symbols.iter().position(|s| s == symbol).map(|i| &*object.sections[i].name);
        section.unwrap_or(symbol.name())
    }

    /// Kind, place, target and addend of each relocation in the section `name`.
    fn relocations<'a>(object: &'a Object, name: &str) -> Vec<(u8, u32, &'a str, i32)> {
        let section = object.sections.iter().find(|s| s.name == name).unwrap();
        section.relocations.iter().map(|r| (r.kind, r.offset, target(object, r), r.addend)).collect()
    }

    const CODE: &str = "A CSEG size 8 flags 20 addr 0";

    #[test]
    fn each_area_has_its_section() {
        let areas = [
            ("DSEG", "0", ".mcs51.data1.bss.a_b.DSEG"),
            ("OSEG", "4", ".mcs51.data1.bss.a_b.OSEG.7"),
            ("ISEG", "0", ".mcs51.data2.bss.a_b.ISEG"),
            ("BSEG", "80", ".mcs51.bit.bss.a_b.BSEG"),
            ("XSEG", "40", ".mcs51.xdata.bss.a_b.XSEG"),
            ("HOME", "20", ".text.a_b.HOME"),
            ("CSEG", "20", ".text.a_b.CSEG"),
            ("CONST", "20", ".mcs51.code.rodata.a_b.CONST"),
            ("GSINIT", "20", ".mcs51.start.init.a_b.GSINIT"),
            (".mcs51.vector.3", "20", ".mcs51.vector.3"),
            ("CABS1", "28", ".mcs51.code.at.7.10"),
        ];
        let lines = areas.map(|(name, flags, _)| format!("A {name} size 2 flags {flags} addr 0"));
        let object = converted(&[], &lines.each_ref().map(|l| &**l), &[]);
        let sections = object.sections.iter().map(|s| (&*s.name, s.size, s.bytes.len())).collect::<Vec<_>>();
        let is_ram = |section: &str| section.contains("bss");
        assert_eq!(sections, areas.map(|(_, _, section)| (section, 2, if is_ram(section) { 0 } else { 2 })));
        assert_eq!(object.facts.code, [(".mcs51.code.at.7.10".into(), Span::new(0, 2))]);
    }

    #[test]
    fn banks_and_fixed_places_have_no_section() {
        let areas = [
            "A REG_BANK_0 size 8 flags 4 addr 0",
            "A REG_BANK_2 size 8 flags 4 addr 0",
            "A BIT_BANK size 1 flags 4 addr 0",
            "A SSEG size 1 flags 0 addr 0",
            "A IABS1 size 2 flags 8 addr 40\nS _x Def000040",
            "A XABS1 size 4 flags 48 addr 1100",
        ];
        let object = converted(&["S _P1 Def000090"], &areas, &[]);
        assert!(object.sections.is_empty());
        let facts = Facts {
            is_c: true,
            banks: vec![0, 2],
            bit_bank: true,
            internal: vec![Span::new(0x40, 0x42)],
            external: vec![Span::new(0x1100, 0x1104)],
            numbers: vec![("_P1".into(), 0x90), ("_x".into(), 0x40)],
            ..Facts::default()
        };
        assert_eq!(object.facts, facts);
        assert!(object.symbols.contains(&elf::Symbol::number("_x", 0x40)));
    }

    #[test]
    fn the_opcode_tells_the_kind_of_an_address() {
        let word = |opcode: &str| {
            let line = format!("T 00 00 00 {opcode} 00 03");
            let object = converted(&["S _f Ref000000"], &[CODE], &[&line, "R 00 00 00 00 02 04 00 00"]);
            relocations(&object, ".text.a_b.CSEG").iter().map(|r| (r.0, r.1, r.3)).collect::<Vec<_>>()
        };
        assert_eq!(word("90"), [(elf::R_DPTR16, 1, 3)]);
        assert_eq!(word("02"), [(elf::R_16_BE, 1, 3)]);
        assert_eq!(word("12"), [(elf::R_16_BE, 1, 3)]);
        assert_eq!(word("00"), [(elf::R_HI8, 1, 3), (elf::R_LO8, 2, 3)]);
    }

    #[test]
    fn a_table_has_no_opcodes() {
        let areas = ["A CONST size 3 flags 20 addr 0"];
        let object = converted(&["S _f Ref000000"], &areas, &["T 00 00 00 12 00 00", "R 00 00 00 00 02 04 00 00"]);
        let kinds = relocations(&object, ".mcs51.code.rodata.a_b.CONST").iter().map(|r| r.0).collect::<Vec<_>>();
        assert_eq!(kinds, [elf::R_HI8, elf::R_LO8]);
    }

    #[test]
    fn a_relative_jump_counts_from_its_own_byte() {
        let object = converted(&[], &[CODE], &["T 00 00 00 80 00 00 06", "R 00 00 00 00 F1 05 04 00 00"]);
        assert_eq!(relocations(&object, ".text.a_b.CSEG"), [(elf::R_PCREL8, 1, ".text.a_b.CSEG", 5)]);
    }

    #[test]
    fn a_fixed_place_is_a_number_in_the_code() {
        let areas = [CODE, "A IABS1 size 1 flags 8 addr 24"];
        // MOV 0x24,A, and SETB for bit 3 of the same byte.
        let lines = ["T 00 00 00 F5 00 00 24 D2 00 83 24", "R 00 00 00 00 F1 21 04 00 01 F5 29 08 00 01"];
        let object = converted(&[], &areas, &lines);
        assert_eq!(object.sections[0].bytes[..4], [0xf5, 0x24, 0xd2, 0x23]);
        assert!(object.sections[0].relocations.is_empty());
    }

    #[test]
    fn the_shared_byte_and_its_bits_come_from_the_linker_script() {
        let areas = [CODE, "A BIT_BANK size 1 flags 4 addr 0"];
        let lines = ["T 00 00 00 F5 00 00 00 D2 00 83 00", "R 00 00 00 00 F1 21 04 00 01 F5 29 08 00 01"];
        let object = converted(&[], &areas, &lines);
        let expected = [(elf::R_8, 1, BIT_BANK, 0), (elf::R_8, 3, BIT_BANK_BITS, 3)];
        assert_eq!(relocations(&object, ".text.a_b.CSEG"), expected);
    }

    #[test]
    fn initial_values_go_to_the_variables() {
        let areas = [
            "A XISEG size 2 flags 40 addr 0\nS _x Def000000",
            "A XINIT size 2 flags 20 addr 0\nS __xinit__x Def000000",
        ];
        let object = converted(&["S _f Ref000000"], &areas, &["T 00 00 00 00 00", "R 00 00 00 01 02 03 00 00"]);
        let names = object.sections.iter().map(|s| &*s.name).collect::<Vec<_>>();
        assert_eq!(names, [".mcs51.xdata.init.a_b.XISEG"]);
        assert_eq!(relocations(&object, names[0]).len(), 2);
        assert_eq!(object.facts.uses, ["_f"]);
        // The place of the copy in CODE is not the business of the program.
        assert!(!object.symbols.iter().any(|s| s.name() == "__xinit__x"));
    }

    /// What SDCC 4.5.0 writes with `--debug` for `main` and a handler for interrupt 1.
    fn with_main() -> Object {
        let symbols = ["S __sdcc_gsinit_startup Ref000000", "S __start__stack Ref000000"];
        let areas = [
            "A HOME size 13 flags 20 addr 0\nS C$a.c$1$0_0$1 Def000010\nS __sdcc_program_startup Def000010",
            "A CSEG size 2 flags 20 addr 0\nS _main Def000000\nS _isr Def000001",
            "A GSFINAL size 3 flags 20 addr 0",
        ];
        let lines = [
            "T 00 00 00 02 00 00 32\nR 00 00 00 00 02 04 00 00",
            "T 00 00 0B 02 00 01\nR 00 00 00 00 00 04 00 01",
            "T 00 00 10 02 00 00\nR 00 00 00 00 00 04 00 01",
            "T 00 00 00 22 32\nR 00 00 00 01",
            "T 00 00 00 02 00 10\nR 00 00 00 02 00 04 00 00",
        ];
        converted(&symbols, &areas, &lines)
    }

    #[test]
    fn the_object_with_main_gives_the_vectors() {
        let object = with_main();
        let sections = object.sections.iter().map(|s| (&*s.name, s.size, s.align)).collect::<Vec<_>>();
        assert_eq!(sections, [(".mcs51.vector.1", 3, 1), (".text.a_b.HOME", 3, 8), (".text.a_b.CSEG", 2, 1)]);
        assert_eq!(relocations(&object, ".mcs51.vector.1"), [(elf::R_16_BE, 1, ".text.a_b.CSEG", 1)]);
        let symbols = object.symbols[7..].iter().map(elf::Symbol::name).collect::<Vec<_>>();
        assert_eq!(symbols, ["__sdcc_program_startup", "_main", "_isr"]);
        assert_eq!(object.facts.uses, <[&str; 0]>::default());
    }

    #[test]
    fn code_in_c_shows_what_it_calls_and_how() {
        // f(x, 0): `push acc`, `lcall _f`, `dec sp`. Then g(x), and `mov dptr,#_h`.
        let areas = ["A HOME size 1 flags 20 addr 0", "A CSEG size 10 flags 20 addr 0\nS _h Def00000F"];
        let code = "T 00 00 00 E4 C0 E0 12 00 00 15 81 12 00 00 90 00 0F";
        let symbols = ["S _f Ref000000", "S _g Ref000000"];
        let mut module = module(&symbols, &areas, &[code, "R 00 00 00 01 02 07 00 00 02 0C 00 01 00 0F 00 01"]);
        let functions = |module: &Module| convert(module, "a.rel", 7).unwrap().facts.functions;
        let expected = [("_f", Use::Call(true)), ("_g", Use::Call(false)), ("_h", Use::Address)];
        assert_eq!(functions(&module), expected.map(|(name, how)| (1, name.into(), how)));
        // Assembly has its own ways.
        module.options.1.clear();
        assert_eq!(functions(&module), []);
    }

    #[test]
    fn a_call_of_a_banked_function_is_no_use_of_its_address() {
        // `clr a`, `push acc`, the address of f in r0 to r2, `lcall __sdcc_banked_call`, `dec sp`.
        let areas = ["A HOME size 0 flags 20 addr 0", "A CSEG size 10 flags 20 addr 0"];
        let symbols = ["S _f Ref000000", "S __sdcc_banked_call Ref000000"];
        let code = [
            "T 00 00 00 E4 C0 E0 78 00 00 00 79 00 00 00",
            "R 00 00 00 01 F1 03 07 00 00 F1 83 0B 00 00",
            "T 00 00 07 7A 00 00 00 12 00 00 15 81",
            "R 00 00 00 01 F3 03 04 00 00 02 08 00 01",
        ];
        let functions = converted(&symbols, &areas, &code).facts.functions;
        assert_eq!(functions, ["_f", "_f", "__sdcc_banked_call"].map(|name| (0, name.into(), Use::Call(true))));
    }

    #[test]
    fn an_area_or_a_place_that_cannot_be_linked_is_a_problem() {
        let code = ["T 00 00 00 75 00 00 00", "R 00 00 00 00 F1 21 04 00 01"];
        let bit = ["T 00 00 00 D2 00 80 00", "R 00 00 00 00 F5 29 04 00 01"];
        for (areas, lines, expected) in [
            (vec!["A PSEG size 1 flags 50 addr 0"], vec![], "5: the area PSEG (1 bytes) is not supported: the startup"),
            (vec!["A MINE size 1 flags 4 addr 0"], vec![], "5: the area MINE (1 bytes) is not supported: it shares"),
            (vec!["A BABS size 1 flags 88 addr 0"], vec![], "5: the area BABS (1 bytes) is not supported: this memory"),
            (vec!["A GSINIT2 size 1 flags 20 addr 0"], vec![], "5: the area GSINIT2 (1 bytes) is not supported: it is"),
            (vec!["A GSFINAL size 3 flags 20 addr 0"], vec![], "5: the area GSFINAL (3 bytes) is not supported: it is"),
            (vec!["A REG_BANK_4 size 8 flags 4 addr 0"], vec![], "5: the area REG_BANK_4 (8 bytes) is not supported"),
            (vec!["A XISEG size 1 flags 40 addr 0"], vec![], "5: XISEG and XINIT, its initial values, differ in size"),
            (vec!["A XINIT size 1 flags 20 addr 0"], vec![], "5: XISEG and XINIT, its initial values, differ in size"),
            (
                vec!["A CSEG size 1 flags 20 addr 0\nS ___sdcc_external_startup Def000000"],
                vec![],
                "6: the startup code",
            ),
            (vec![CODE, "A SSEG size 1 flags 0 addr 0"], code.to_vec(), "8: the area SSEG has no place in the image"),
            (vec![CODE, "A DSEG size 1 flags 0 addr 0"], bit.to_vec(), "8: a bit of a variable without a fixed"),
            (vec![CODE, "A IABS size 1 flags 8 addr 0"], bit.to_vec(), "8: the byte at 0x0 has no bits"),
            (
                vec!["A DSEG size 1 flags 0 addr 0"],
                vec!["T 00 00 00 01", "R 00 00 00 00"],
                "5: the area DSEG has contents, but is in RAM",
            ),
        ] {
            let problem = problem(&areas, &lines);
            assert!(problem.starts_with(expected), "{problem:?} instead of {expected:?}");
        }
    }

    #[test]
    fn options_that_change_the_code_of_every_object_are_a_problem() {
        for option in ["--model-huge", "--xstack", "-mds390"] {
            let mut module = module(&[], &[], &[]);
            module.options.1 += &format!(" {option}");
            let problem = convert(&module, "a.rel", 7).err().unwrap();
            assert_eq!(problem, Problem { line: 4, text: format!("{option} is not supported") });
        }
    }

    #[test]
    fn the_file_says_the_memory_model() {
        let models = [("small", 0x0100_0000), ("medium", 0x0200_0000), ("large", 0x0300_0000)];
        for (options, flags) in [("", 0), ("-mmcs51", 0)].into_iter().chain(models) {
            let mut module = module(&[], &[], &[]);
            module.options.1 = if flags == 0 { options.into() } else { format!("-mmcs51 --model-{options}") };
            assert_eq!(convert(&module, "a.rel", 7).ok().unwrap().flags, flags, "{options}");
            assert_eq!(elf::write(&[], &[], flags)[36..40], flags.to_le_bytes());
        }
    }
}
