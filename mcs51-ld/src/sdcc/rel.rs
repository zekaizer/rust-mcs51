//! The object files of `sdas8051`: text with one record in a line. The format is that of `aslink/format.txt` in the
//! documentation of SDCC, with the additions that SDCC 4.5.0 writes: addresses of three bytes, and the flags of an area
//! that say which memory it is in.

use std::fmt;

/// What a line of the file says that this linker cannot use.
#[derive(Debug, PartialEq)]
pub struct Problem {
    pub line: usize,
    pub text: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}: {}", self.line, self.text)
    }
}

#[derive(Debug, Default)]
pub struct Module {
    /// Empty if the source has no `.module`.
    pub name: String,
    /// The options of the compiler, and the line that has them.
    pub options: (usize, String),
    pub symbols: Vec<Symbol>,
    pub areas: Vec<Area>,
}

#[derive(Debug)]
pub struct Symbol {
    pub line: usize,
    pub name: String,
    pub place: Place,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// Another object defines it.
    Outside,
    /// A number, without a memory: a special function register, a bit, or a variable at a fixed address.
    Number(u32),
    /// An area, and the offset in it. In an absolute area, the address.
    Area(usize, u32),
}

#[derive(Debug)]
pub struct Area {
    pub line: usize,
    pub name: String,
    pub size: u32,
    pub memory: Memory,
    /// Areas of the same name in other objects are at the same place.
    pub overlay: bool,
    /// The place, if the source gives one with `.org`.
    pub address: Option<u32>,
    /// `None` where the source only reserves space.
    pub bytes: Vec<Option<u8>>,
    pub relocations: Vec<Relocation>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Memory {
    Code,
    /// Internal RAM. The flags do not tell the first 128 bytes from the others.
    Data,
    Bit,
    Xdata,
    Pdata,
}

/// The bytes at `offset` hold a place that is only known when linking.
#[derive(Debug, PartialEq)]
pub struct Relocation {
    pub line: usize,
    pub offset: u32,
    pub field: Field,
    pub target: Target,
    /// What to add to the address of `target`.
    pub addend: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Field {
    /// Two bytes, the high one first.
    Word,
    /// The address in `ajmp` and `acall`.
    Jump11,
    Low,
    High,
    /// A direct address, or that of a bit.
    Direct,
    /// Bit `n` of the byte at the place.
    BitOf(u8),
    /// The distance from the next byte.
    Relative,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    Area(usize),
    Symbol(usize),
}

/// Flags of an area.
const OVERLAY: u32 = 0x04;
const ABSOLUTE: u32 = 0x08;
const MEMORIES: [(u32, Memory); 5] =
    [(0x20, Memory::Code), (0, Memory::Data), (0x80, Memory::Bit), (0x40, Memory::Xdata), (0x50, Memory::Pdata)];

/// Flag of a relocation: the index is that of a symbol, not of an area.
const SYMBOL: u32 = 0x02;

/// Any version of the format with addresses in hexadecimal, high byte first.
pub fn is_object(file: &[u8]) -> bool {
    let mut lines = file.split(|byte| *byte == b'\n');
    lines.find(|line| !line.starts_with(b";")).is_some_and(|line| line.starts_with(b"XH"))
}

/// No memory has more bytes, or bits.
const LARGEST: u32 = 0x1_0000;

type Result<T> = std::result::Result<T, String>;

impl Module {
    pub fn parse(text: &str) -> std::result::Result<Module, Problem> {
        let mut reader = Reader::default();
        let mut last = 0;
        for (i, line) in text.lines().enumerate() {
            last = i + 1;
            reader.line(last, line).map_err(|text| Problem { line: last, text })?;
        }
        reader.finish().map_err(|text| Problem { line: last, text })
    }
}

#[derive(Default)]
struct Reader {
    module: Module,
    has_format: bool,
    /// How many areas and symbols the header announces.
    announced: Option<(usize, usize)>,
    /// A T line waits for its R line.
    bytes: Option<Vec<u8>>,
}

impl Reader {
    fn line(&mut self, number: usize, line: &str) -> Result<()> {
        if line.starts_with(';') {
            return Ok(());
        }
        let fields = line.split_ascii_whitespace().collect::<Vec<_>>();
        if !self.has_format {
            return match fields[..] {
                ["XH3"] => {
                    self.has_format = true;
                    Ok(())
                }
                _ => Err(format!("the format is {line:?}, but this linker reads only XH3, that of SDCC 4.5.0")),
            };
        }
        if self.bytes.is_some() != matches!(fields.first(), Some(&"R")) && !fields.is_empty() {
            return Err("a T line and an R line belong together, but one of them is missing".into());
        }
        match fields[..] {
            [] => {}
            ["H", areas, "areas", symbols, "global", "symbols"] => {
                self.announced = Some((hex(areas)? as usize, hex(symbols)? as usize));
            }
            ["M", name] => self.module.name = name.into(),
            ["O", ..] => self.module.options = (number, line[1..].trim().into()),
            ["S", name, value] => {
                let place = match (value.split_at_checked(3), self.module.areas.len()) {
                    (Some(("Ref", _)), _) => Place::Outside,
                    (Some(("Def", value)), 0) => Place::Number(hex(value)?),
                    (Some(("Def", value)), areas) => Place::Area(areas - 1, hex(value)?),
                    _ => return Err(format!("{value:?} is neither a Def nor a Ref")),
                };
                self.module.symbols.push(Symbol { line: number, name: name.into(), place });
            }
            ["A", name, "size", size, "flags", flags, "addr", address] => {
                self.area(number, name, hex(size)?, hex(flags)?, hex(address)?)?;
            }
            ["T", ref bytes @ ..] => self.bytes = Some(bytes.iter().map(|b| byte(b)).collect::<Result<_>>()?),
            ["R", ref entries @ ..] => {
                let entries = entries.iter().map(|b| byte(b)).collect::<Result<Vec<_>>>()?;
                let bytes = self.bytes.take().expect("checked above");
                self.contents(number, &bytes, &entries)?;
            }
            _ => return Err(format!("this linker does not know the record {:?}", fields[0])),
        }
        Ok(())
    }

    fn area(&mut self, line: usize, name: &str, size: u32, flags: u32, address: u32) -> Result<()> {
        let unknown = || format!("the area {name} has the unknown flags {flags:#x}");
        let memory = MEMORIES.iter().find(|(bits, _)| flags & !(OVERLAY | ABSOLUTE) == *bits);
        let (_, memory) = *memory.ok_or_else(unknown)?;
        if size > LARGEST || address > LARGEST - size {
            return Err(format!("the area {name} does not fit in 64 KiB"));
        }
        self.module.areas.push(Area {
            line,
            name: name.into(),
            size,
            memory,
            overlay: flags & OVERLAY != 0,
            address: (flags & ABSOLUTE != 0).then_some(address),
            bytes: vec![None; size as usize],
            relocations: Vec::new(),
        });
        Ok(())
    }

    /// `bytes` are those of the T line: an address of three bytes, then the contents. `entries` are those of the R line:
    /// two zeros, the index of the area, then the relocations.
    fn contents(&mut self, line: usize, bytes: &[u8], entries: &[u8]) -> Result<()> {
        let ([a, b, c, contents @ ..], [0, 0, high, low, entries @ ..]) = (bytes, entries) else {
            return Err("the T line or the R line is too short, or the R line does not start with 00 00".into());
        };
        let areas = &mut self.module.areas;
        let index = usize::from(u16::from_be_bytes([*high, *low]));
        let area = areas.get(index).ok_or_else(|| format!("there is no area {index}"))?;
        let address = u32::from_be_bytes([0, *a, *b, *c]);
        let offset = address.checked_sub(area.address.unwrap_or(0)).ok_or("the bytes are before their area")?;

        let (mut out, mut relocations) = (Vec::new(), Vec::new());
        let mut done = 0;
        let mut entries = entries.iter().map(|entry| u32::from(*entry));
        while let Some(first) = entries.next() {
            // Four bits more follow if the upper four are set.
            let mut next = || entries.next().ok_or("the R line ends within a relocation");
            let mode = if first >= 0xf0 { (first & 0xf) << 8 | next()? } else { first };
            let at = next()? as usize;
            let index = (next()? << 8 | next()?) as usize;

            // The index of a byte counts those of the address too.
            let at = at.checked_sub(3).filter(|at| *at >= done);
            let at = at.ok_or("the relocations of the R line overlap or are not in ascending order")?;
            let shape = Shape::of(mode & !SYMBOL).ok_or_else(|| format!("unknown relocation mode {mode:#x}"))?;
            let missing = "a relocation of the R line is beyond the end of the T line";
            out.extend_from_slice(contents.get(done..at).ok_or(missing)?);
            let value = contents.get(at..at + shape.width()).ok_or(missing)?;
            done = at + value.len();

            let (target, size) = match mode & SYMBOL {
                0 => (Target::Area(index), areas.get(index).map(|area| area.address.unwrap_or(0) + area.size)),
                _ => (Target::Symbol(index), self.module.symbols.get(index).map(|_| 0)),
            };
            let size = size.ok_or_else(|| format!("a relocation is for {target:?}, which the file does not have"))?;
            // A word does not show its sign. Beyond the end of the area it is a place before the start.
            let word = || match u16::from_be_bytes([value[0], value[1]]) {
                word if u32::from(word) <= size => word.into(),
                word => i32::from(word as i16),
            };
            let start = offset + out.len() as u32;
            let (field, addend) = match shape {
                Shape::Word => (Field::Word, word()),
                Shape::Jump11 => (Field::Jump11, word()),
                Shape::Byte(field) => (field, i32::from_be_bytes([value[0], value[1], value[2], 0]) >> 8),
                // The low byte is the address of the byte, the middle one 0x80 and the number of the bit.
                Shape::Bit => match *value {
                    [0, bit @ 0x80..0x88, byte] => (Field::BitOf(bit & 7), byte.into()),
                    _ => return Err("the relocation of a bit has an unknown form".into()),
                },
                Shape::Third => {
                    // An address has two bytes.
                    out.push(0);
                    continue;
                }
            };
            match shape {
                Shape::Word => out.extend([0, 0]),
                // The opcode is behind the address in the file.
                Shape::Jump11 => out.extend([value[2], 0]),
                _ => out.push(0),
            }
            relocations.push(Relocation { line, offset: start, field, target, addend });
        }
        out.extend_from_slice(&contents[done..]);

        let area = &mut areas[index];
        let places = area.bytes.get_mut(offset as usize..).and_then(|rest| rest.get_mut(..out.len()));
        let places = places.ok_or_else(|| format!("the bytes go beyond the end of the area {}", area.name))?;
        if places.iter().any(Option::is_some) {
            return Err(format!("the area {} has two contents for the same place", area.name));
        }
        places.iter_mut().zip(out).for_each(|(place, byte)| *place = Some(byte));
        area.relocations.extend(relocations);
        Ok(())
    }

    fn finish(self) -> Result<Module> {
        let found = (self.module.areas.len(), self.module.symbols.len());
        if self.announced != Some(found) || self.bytes.is_some() {
            return Err("the file is not complete: it has fewer areas, symbols or lines than it announces".into());
        }
        Ok(self.module)
    }
}

/// How the T line holds a value that needs a relocation.
#[derive(Clone, Copy)]
enum Shape {
    Word,
    /// The address, then the opcode.
    Jump11,
    /// Three bytes, of which the linker keeps one.
    Byte(Field),
    Third,
    Bit,
}

impl Shape {
    /// The bits of `mode` are in `format.txt`, but for 0x400: a bit of a byte that can be moved.
    fn of(mode: u32) -> Option<Shape> {
        Some(match mode {
            0x000 => Shape::Word,
            0x008 => Shape::Jump11,
            0x101 | 0x109 => Shape::Byte(Field::Low),
            0x181 | 0x189 => Shape::Byte(Field::High),
            0x301 => Shape::Third,
            0x121 => Shape::Byte(Field::Direct),
            0x105 => Shape::Byte(Field::Relative),
            0x529 => Shape::Bit,
            _ => return None,
        })
    }

    fn width(self) -> usize {
        if matches!(self, Shape::Word) { 2 } else { 3 }
    }
}

fn hex(text: &str) -> Result<u32> {
    u32::from_str_radix(text, 16).map_err(|_| format!("{text:?} is not a number"))
}

fn byte(text: &str) -> Result<u8> {
    u8::from_str_radix(text, 16).map_err(|_| format!("{text:?} is not a byte"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "XH3\nH 3 areas 2 global symbols\nM test\nO -mmcs51 --model-small\nS _out Ref000000\n\
                        S _P1 Def000090\nA _CODE size 0 flags 0 addr 0\nA CSEG size 6 flags 20 addr 0\n\
                        A IABS1 size 1 flags 8 addr 24\n";

    fn parse(lines: &str) -> Module {
        Module::parse(&format!("{HEAD}{lines}")).unwrap()
    }

    fn problem(text: &str) -> String {
        Module::parse(text).unwrap_err().to_string()
    }

    #[test]
    fn names_places_and_memories() {
        let module = parse("");
        assert_eq!((&*module.name, &module.options), ("test", &(4, "-mmcs51 --model-small".into())));
        let symbols = module.symbols.iter().map(|s| (&*s.name, s.place)).collect::<Vec<_>>();
        assert_eq!(symbols, [("_out", Place::Outside), ("_P1", Place::Number(0x90))]);
        let areas = module.areas.iter().map(|a| (&*a.name, a.size, a.memory, a.address)).collect::<Vec<_>>();
        assert_eq!(
            areas,
            [("_CODE", 0, Memory::Data, None), ("CSEG", 6, Memory::Code, None), ("IABS1", 1, Memory::Data, Some(0x24))]
        );
    }

    #[test]
    fn an_object_with_debug_information_starts_with_a_comment() {
        let text = format!(";!FILE test.asm\n{HEAD}");
        assert!(is_object(text.as_bytes()) && is_object(HEAD.as_bytes()));
        assert!(!is_object(b"\x7fELF\nXH3\n") && !is_object(b"!<arch>\n") && !is_object(b";"));
        assert_eq!(Module::parse(&text).unwrap().areas.len(), 3);
    }

    #[test]
    fn a_symbol_behind_an_area_is_in_it() {
        let text = "XH3\nH 1 areas 1 global symbols\nA CSEG size 6 flags 20 addr 0\nS _f Def000002\n";
        assert_eq!(Module::parse(text).unwrap().symbols[0].place, Place::Area(0, 2));
    }

    type Value = (u32, Field, Target, i32);

    /// The contents of CSEG and what there is to relocate in it.
    fn contents(lines: &str) -> (Vec<Option<u8>>, Vec<Value>) {
        let area = parse(lines).areas.swap_remove(1);
        let relocations = area.relocations.iter().map(|r| (r.offset, r.field, r.target, r.addend)).collect();
        (area.bytes, relocations)
    }

    #[test]
    fn a_value_takes_more_bytes_in_the_file_than_in_the_image() {
        let (bytes, relocations) = contents("T 00 00 01 74 00 12 34 E5\nR 00 00 00 01 F1 03 04 00 00\n");
        assert_eq!(bytes, [None, Some(0x74), Some(0), Some(0xe5), None, None]);
        assert_eq!(relocations, [(2, Field::Low, Target::Symbol(0), 0x1234)]);
    }

    #[test]
    fn the_opcode_of_a_short_jump_comes_before_the_address() {
        let (bytes, relocations) = contents("T 00 00 00 00 04 11 22\nR 00 00 00 01 08 03 00 01\n");
        assert_eq!(bytes[..3], [Some(0x11), Some(0), Some(0x22)]);
        assert_eq!(relocations, [(0, Field::Jump11, Target::Area(1), 4)]);
    }

    #[test]
    fn each_mode_has_its_field() {
        for (value, mode, field, addend) in [
            ("00 05", "00", Field::Word, 5),
            ("FF FF", "00", Field::Word, -1),
            ("FF FF FF", "F1 01", Field::Low, -1),
            ("00 00 05", "F1 81", Field::High, 5),
            ("00 00 05", "F1 0B", Field::Low, 5),
            ("00 00 05", "F1 8B", Field::High, 5),
            ("00 00 05", "F1 21", Field::Direct, 5),
            ("00 00 05", "F1 05", Field::Relative, 5),
            ("00 83 05", "F5 29", Field::BitOf(3), 5),
        ] {
            let (target, index) = if mode.ends_with('B') { (Target::Symbol(0), 0) } else { (Target::Area(1), 1) };
            let lines = format!("T 00 00 00 {value}\nR 00 00 00 01 {mode} 03 00 0{index}\n");
            assert_eq!(contents(&lines).1, [(0, field, target, addend)], "{lines}");
        }
        assert_eq!(contents("T 00 00 00 00 00 00\nR 00 00 00 01 F3 01 03 00 01\n").0[..2], [Some(0), None]);
    }

    #[test]
    fn offsets_in_an_absolute_area_are_addresses() {
        let module = parse("T 00 00 24 07\nR 00 00 00 02\n");
        assert_eq!(module.areas[2].bytes, [Some(7)]);
    }

    #[test]
    fn a_problem_names_its_line() {
        let after = |lines: &str| problem(&format!("{HEAD}{lines}"));
        for (problem, expected) in [
            (problem("XH2\nH 0 areas 0 global symbols\n"), "1: the format is \"XH2\""),
            (problem("XH3\nH 0 areas 0 global symbols\nB a\n"), "3: this linker does not know the record \"B\""),
            (problem("XH3\nH 1 areas 0 global symbols\nA X size 1 flags 1 addr 0\n"), "3: the area X has the unknown"),
            (problem("XH3\nH 1 areas 0 global symbols\nA X size 1FFFF flags 0 addr 0\n"), "3: the area X does not fit"),
            (problem("XH3\nH 2 areas 0 global symbols\n"), "2: the file is not complete"),
            (after("T 00 00 00 01\nT 00 00 01 02\n"), "11: a T line and an R line belong together"),
            (after("R 00 00 00 01\n"), "10: a T line and an R line belong together"),
            (after("T 00 00 00 01\n"), "10: the file is not complete"),
            (after("T 00 00 00 XX\nR 00 00 00 01\n"), "10: \"XX\" is not a byte"),
            (after("T 00 00 05 01 02\nR 00 00 00 01\n"), "11: the bytes go beyond the end of the area CSEG"),
            (after("T 00 00 00 01\nR 00 00 00 07\n"), "11: there is no area 7"),
            (after("T 00 00 00 01\nR 00 00 00 02\n"), "11: the bytes are before their area"),
            (after("T 00 00 00 00 00\nR 00 00 00 01 40 03 00 01\n"), "11: unknown relocation mode 0x40"),
            (after("T 00 00 00 00 00\nR 00 00 00 01 02 03 00 07\n"), "11: a relocation is for Symbol(7)"),
            (after("T 00 00 00 00\nR 00 00 00 01 00 03 00 01\n"), "11: a relocation of the R line is beyond"),
            (after("T 00 00 00 00 00\nR 00 00 00 01 00 03\n"), "11: the R line ends within a relocation"),
            (
                after("T 00 00 00 01\nR 00 00 00 01\nT 00 00 00 01\nR 00 00 00 01\n"),
                "13: the area CSEG has two contents for the same place",
            ),
        ] {
            assert!(problem.starts_with(expected), "{problem:?} instead of {expected:?}");
        }
    }
}
