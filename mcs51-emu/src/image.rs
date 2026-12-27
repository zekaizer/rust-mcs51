//! Programs from files.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{env, error, fmt, io, str};

/// A linked program, to be [loaded](crate::Machine::load) into a machine.
///
/// ```
/// use mcs51_emu::{Config, Image, Machine};
///
/// // mov P1, #0x55; sjmp .
/// let image = Image::parse(b":0500000075905580FE23\n:00000001FF\n")?;
///
/// let mut machine = Machine::new(Config::default(), ());
/// machine.load(&image);
/// assert_eq!(machine.bus.code.read(2), Some(0x55));
/// # Ok::<(), mcs51_emu::image::ParseError>(())
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct Image {
    /// In ascending order, with a gap between two.
    pub(crate) segments: Vec<(usize, Vec<u8>)>,
    /// What [`Image::symbol`] answers.
    symbols: BTreeMap<String, Result<u16, SymbolError>>,
    /// Functions and labels in program memory.
    functions: BTreeMap<u16, String>,
}

impl Image {
    /// Reads the contents of an ELF file or of an Intel HEX file, whichever `file` holds.
    ///
    /// Of an ELF file, program memory is what the sections with contents say, at the address where they are loaded. The
    /// gaps between them stay without a program. A HEX file has no symbols.
    pub fn parse(file: &[u8]) -> Result<Image, ParseError> {
        if file.starts_with(b"\x7fELF") {
            elf(file)
        } else if file.trim_ascii_start().starts_with(b":") {
            hex(file)
        } else {
            Err(ParseError::UnknownFormat)
        }
    }

    /// Reads an ELF file or an Intel HEX file. See [`Image::parse`].
    pub fn read(path: impl AsRef<Path>) -> Result<Image, Error> {
        let path = path.as_ref();
        let file = std::fs::read(path).map_err(|source| Error::Read { path: path.into(), source })?;
        Image::parse(&file).map_err(|source| Error::Parse { path: path.into(), source })
    }

    /// Builds the program `name` of the package in the folder `package` with `cargo build --release` and reads it. A test
    /// then never runs an image that is out of date.
    ///
    /// cargo starts a test in the folder of its own package, and a relative path counts from there. Messages of the
    /// compiler go to stderr. Options of the outer cargo, such as `--offline`, do not reach the inner one; the environment
    /// and `.cargo/config.toml` do.
    ///
    /// Tests can call this at the same time: cargo lets one of them build and the others wait. Where many tests need the
    /// same image, a [`LazyLock`](std::sync::LazyLock) asks cargo once and shows an error once:
    ///
    /// ```no_run
    /// use std::sync::LazyLock;
    /// use mcs51_emu::Image;
    ///
    /// static FIRMWARE: LazyLock<Image> =
    ///     LazyLock::new(|| Image::from_cargo("..", "hello").expect("the firmware builds"));
    /// ```
    pub fn from_cargo(package: impl AsRef<Path>, name: &str) -> Result<Image, Error> {
        let error = |source| Error::Cargo { name: name.into(), source };
        // cargo sets this for the tests it runs. A test that a debugger starts has only the usual path.
        let output = Command::new(env::var_os("CARGO").unwrap_or("cargo".into()))
            .args(["build", "--release", "--quiet", "--message-format=json-render-diagnostics", "--bin", name])
            .current_dir(package)
            .stderr(Stdio::inherit())
            .output()
            .map_err(error)?;
        if !output.status.success() {
            return Err(error(io::Error::other(output.status.to_string())));
        }
        let messages = String::from_utf8_lossy(&output.stdout);
        let program = messages.lines().rev().find_map(executable);
        Image::read(program.ok_or_else(|| error(io::Error::other("cargo does not say where the program is")))?)
    }

    /// The program `bytes` at `address`.
    pub fn from_binary(address: usize, bytes: &[u8]) -> Image {
        Image { segments: vec![(address, bytes.to_vec())], symbols: BTreeMap::new(), functions: BTreeMap::new() }
    }

    /// The parts of program memory that the program fills: address and contents, in ascending order. There is a gap
    /// between one and the next.
    pub fn segments(&self) -> impl Iterator<Item = (usize, &[u8])> {
        self.segments.iter().map(|(address, bytes)| (*address, bytes.as_slice()))
    }

    /// The address of a variable or function, in the memory where the program has it.
    ///
    /// The name is the one in the file. A Rust `static` with `#[unsafe(no_mangle)]` has its own name there behind a `_`, as
    /// in C.
    ///
    /// ```
    /// use mcs51_emu::{Image, Machine};
    ///
    /// /// The 16-bit counter `TICKS` of the firmware.
    /// fn ticks<D>(machine: &Machine<D>, image: &Image) -> u16 {
    ///     let at = usize::from(image.symbol("_TICKS").expect("the firmware counts"));
    ///     u16::from_le_bytes([machine.bus.xdata[at], machine.bus.xdata[at + 1]])
    /// }
    /// ```
    pub fn symbol(&self, name: &str) -> Result<u16, SymbolError> {
        self.symbols.get(name).cloned().unwrap_or_else(|| Err(SymbolError::Unknown { name: name.into() }))
    }

    /// The function or label that the program address `address` belongs to, and how far behind its start it is. `None`
    /// where the image has no program or no name.
    pub fn function_at(&self, address: u16) -> Option<(&str, u16)> {
        let filled = |(start, bytes): (usize, &[u8])| (start..start + bytes.len()).contains(&address.into());
        let (start, name) = self.functions.range(..=address).next_back().filter(|_| self.segments().any(filled))?;
        Some((name, address - start))
    }
}

/// Without the contents, which would fill the screen.
impl fmt::Debug for Image {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let range = |(start, bytes): (usize, &[u8])| format!("{start:#06x}..{:#06x}", start + bytes.len());
        f.debug_struct("Image")
            .field("segments", &format_args!("[{}]", self.segments().map(range).collect::<Vec<_>>().join(", ")))
            .field("symbols", &self.symbols.len())
            .finish_non_exhaustive()
    }
}

/// Why [`Image::parse`] does not accept a file.
///
/// ```
/// use mcs51_emu::{Image, image::ParseError};
///
/// // The last digit of the first line is wrong.
/// let error = Image::parse(b":0500000075905580FE24\n:00000001FF\n").unwrap_err();
/// assert_eq!(error, ParseError::Checksum { line: 1 });
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ParseError {
    /// It is neither an ELF file nor an Intel HEX file.
    UnknownFormat,
    /// It is an ELF file for another processor.
    OtherProcessor {
        /// The number of that processor in ELF files. The 8051 has 165.
        machine: u16,
    },
    /// It is an object file or a library, not a linked program.
    NotLinked,
    /// The ELF file is cut off or contradicts itself.
    DamagedElf {
        /// The place in the file that is missing or wrong.
        offset: usize,
    },
    /// A line of a HEX file is not a colon and pairs of hexadecimal digits.
    NotARecord {
        /// The first line is 1.
        line: usize,
    },
    /// A record of a HEX file is longer or shorter than it says, or than its type allows.
    RecordLength {
        /// The first line is 1.
        line: usize,
    },
    /// A record of a HEX file does not match its checksum.
    Checksum {
        /// The first line is 1.
        line: usize,
    },
    /// A record of a HEX file has a type that Intel does not define.
    RecordType {
        /// The first line is 1.
        line: usize,
        /// The type.
        kind: u8,
    },
    /// A HEX file has no end record, so a part of it may be missing.
    NoEndRecord,
    /// A part of the file is not in the first 16 MiB. No 8051 has more program memory, with banks or without.
    TooHigh {
        /// The address of the part.
        address: usize,
    },
    /// Two parts of the file set the same byte of program memory.
    Overlap {
        /// The address of the first such byte.
        address: usize,
    },
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            ParseError::UnknownFormat => write!(f, "neither an ELF file nor an Intel HEX file"),
            ParseError::OtherProcessor { machine } => {
                write!(f, "an ELF file for another processor (machine {machine})")
            }
            ParseError::NotLinked => write!(f, "an ELF file that is not linked"),
            ParseError::DamagedElf { offset } => write!(f, "the ELF file is damaged at byte {offset:#x}"),
            ParseError::NotARecord { line } => write!(f, "line {line}: not a record of Intel HEX"),
            ParseError::RecordLength { line } => write!(f, "line {line}: wrong length"),
            ParseError::Checksum { line } => write!(f, "line {line}: wrong checksum"),
            ParseError::RecordType { line, kind } => write!(f, "line {line}: unknown type {kind}"),
            ParseError::NoEndRecord => write!(f, "the end of the HEX file is missing"),
            ParseError::TooHigh { address } => write!(f, "no 8051 has program memory at {address:#x}"),
            ParseError::Overlap { address } => write!(f, "two contents for program memory at {address:#06x}"),
        }
    }
}

impl error::Error for ParseError {}

/// Why [`Image::read`] or [`Image::from_cargo`] has no image.
///
/// ```
/// use mcs51_emu::{Image, image::Error};
///
/// let error = Image::read("no/such/file.elf").unwrap_err();
/// assert!(matches!(error, Error::Read { .. }));
/// assert!(error.to_string().contains("no/such/file.elf"));
/// ```
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// The file cannot be read.
    Read {
        /// The file.
        path: PathBuf,
        /// What the system says.
        source: io::Error,
    },
    /// The file is not a program for the 8051.
    Parse {
        /// The file.
        path: PathBuf,
        /// What is wrong with it.
        source: ParseError,
    },
    /// cargo does not build the program. Its messages went to stderr.
    Cargo {
        /// The name of the program.
        name: String,
        /// Why cargo does not start, or the status with which it ended.
        source: io::Error,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Read { path, .. } => write!(f, "cannot read {}", path.display()),
            Error::Parse { path, .. } => write!(f, "{} is not a program for the 8051", path.display()),
            Error::Cargo { name, .. } => write!(f, "cargo does not build {name}"),
        }
    }
}

impl error::Error for Error {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Error::Read { source, .. } | Error::Cargo { source, .. } => Some(source),
            Error::Parse { source, .. } => Some(source),
        }
    }
}

/// Why [`Image::symbol`] has no address.
///
/// ```
/// use mcs51_emu::{Image, image::SymbolError};
///
/// let error = Image::from_binary(0, &[0x80, 0xfe]).symbol("TICKS").unwrap_err();
/// assert_eq!(error, SymbolError::Unknown { name: "TICKS".into() });
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SymbolError {
    /// The image has no symbol of this name. A HEX file has none at all.
    Unknown {
        /// The name.
        name: String,
    },
    /// Several local symbols have the name, and no global one.
    Ambiguous {
        /// The name.
        name: String,
    },
    /// The symbol is a number above 0xffff, which no memory of an 8051 has as an address.
    NotAnAddress {
        /// The name.
        name: String,
        /// The number.
        value: u32,
    },
}

impl fmt::Display for SymbolError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            SymbolError::Unknown { name } => write!(f, "the image has no symbol {name}"),
            SymbolError::Ambiguous { name } => write!(f, "the image has several symbols {name}"),
            SymbolError::NotAnAddress { name, value } => write!(f, "the symbol {name} is {value:#x}, not an address"),
        }
    }
}

impl error::Error for SymbolError {}

/// The path of the program in a message of `cargo build --message-format=json`, if the message is about one.
fn executable(message: &str) -> Option<String> {
    let (_, rest) = message.split_once(r#""executable":""#)?;
    let mut path = String::new();
    let mut characters = rest.chars();
    loop {
        match characters.next()? {
            '"' => return Some(path),
            // A path has a quotation mark or another backslash behind this one.
            '\\' => path.push(characters.next()?),
            character => path.push(character),
        }
    }
}

/// Program memory while a file is read.
#[derive(Default)]
struct Contents(BTreeMap<usize, u8>);

impl Contents {
    fn add(&mut self, address: usize, bytes: &[u8]) -> Result<(), ParseError> {
        // The addresses of chips with a linear program memory have 24 bits.
        const END: usize = 0x100_0000;
        if address >= END || bytes.len() > END - address {
            return Err(ParseError::TooHigh { address });
        }
        for (address, byte) in (address..).zip(bytes) {
            if self.0.insert(address, *byte).is_some() {
                return Err(ParseError::Overlap { address });
            }
        }
        Ok(())
    }

    fn segments(self) -> Vec<(usize, Vec<u8>)> {
        let mut segments: Vec<(usize, Vec<u8>)> = Vec::new();
        for (address, byte) in self.0 {
            match segments.last_mut() {
                Some((start, bytes)) if *start + bytes.len() == address => bytes.push(byte),
                _ => segments.push((address, vec![byte])),
            }
        }
        segments
    }
}

fn elf(file: &[u8]) -> Result<Image, ParseError> {
    const MCS51: u16 = 165;
    const EXECUTABLE: u16 = 2;
    const LOAD: usize = 1;
    const SYMBOL_TABLE: usize = 2;
    const NO_BITS: usize = 8;
    const ALLOCATED: usize = 2;
    const INSTRUCTIONS: usize = 4;
    const LOCAL: u8 = 0;
    const UNDEFINED: u16 = 0;
    // Types of symbols. Below `FUNCTION` are variables and the labels of an assembler or a linker script, above it the
    // names of sections and files.
    const FUNCTION: u8 = 2;

    let file = Elf(file);
    match file.half(18)? {
        MCS51 => {}
        machine => return Err(ParseError::OtherProcessor { machine }),
    }
    // 32 bits, the low byte first.
    if file.bytes(4, 2)? != [1, 1] {
        return Err(ParseError::DamagedElf { offset: 4 });
    }
    if file.half(16)? != EXECUTABLE {
        return Err(ParseError::NotLinked);
    }

    let segments = file.table(28, 42, 44)?;
    let sections = file.table(32, 46, 48)?;
    let mut contents = Contents::default();
    for section in &sections {
        let (kind, flags) = (file.word(section + 4)?, file.word(section + 8)?);
        let (offset, size) = (file.word(section + 16)?, file.word(section + 20)?);
        if flags & ALLOCATED == 0 || kind == NO_BITS || size == 0 {
            continue;
        }
        // The address of a section is where the program uses it. Where it is in program memory, its segment says.
        let mut load = None;
        for segment in &segments {
            let start = file.word(segment + 4)?;
            if file.word(*segment)? == LOAD && (start..start + file.word(segment + 16)?).contains(&offset) {
                load = Some(file.word(segment + 12)? + offset - start);
            }
        }
        contents.add(load.ok_or(ParseError::DamagedElf { offset: *section })?, file.bytes(offset, size)?)?;
    }

    let mut symbols = BTreeMap::new();
    let mut locals = BTreeMap::new();
    let mut functions = BTreeMap::new();
    for table in &sections {
        if file.word(table + 4)? != SYMBOL_TABLE {
            continue;
        }
        let (start, size) = (file.word(table + 16)?, file.word(table + 20)?);
        let names = sections.get(file.word(table + 24)?).ok_or(ParseError::DamagedElf { offset: table + 24 })?;
        let names = file.word(names + 16)?;
        for symbol in (start..start + size).step_by(16) {
            let (name, value) = (file.text(names + file.word(symbol)?)?, file.word(symbol + 4)?);
            let info = file.bytes(symbol + 12, 1)?[0];
            let (binding, kind) = (info >> 4, info & 15);
            let section = file.half(symbol + 14)?;
            if name.is_empty() || section == UNDEFINED || kind > FUNCTION {
                continue;
            }
            let address = u16::try_from(value);
            let answer = address.map_err(|_| SymbolError::NotAnAddress { name: name.into(), value: value as u32 });
            if binding == LOCAL {
                let ambiguous = || Err(SymbolError::Ambiguous { name: name.into() });
                locals.entry(name.to_string()).and_modify(|a| *a = ambiguous()).or_insert(answer);
            } else {
                symbols.insert(name.to_string(), answer);
            }
            // The number of an absolute symbol is not in the table.
            let flags = sections.get(usize::from(section)).map_or(Ok(0), |s| file.word(s + 8))?;
            if let Ok(address) = address
                && flags & INSTRUCTIONS != 0
                && (kind == FUNCTION || !functions.contains_key(&address))
            {
                functions.insert(address, name.to_string());
            }
        }
    }
    for (name, answer) in locals {
        symbols.entry(name).or_insert(answer);
    }
    Ok(Image { segments: contents.segments(), symbols, functions })
}

/// Access to an ELF file. What is behind its end is an error.
struct Elf<'a>(&'a [u8]);

impl<'a> Elf<'a> {
    fn bytes(&self, at: usize, size: usize) -> Result<&'a [u8], ParseError> {
        self.0.get(at..).and_then(|rest| rest.get(..size)).ok_or(ParseError::DamagedElf { offset: at })
    }

    fn half(&self, at: usize) -> Result<u16, ParseError> {
        let bytes = self.bytes(at, 2)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    fn word(&self, at: usize) -> Result<usize, ParseError> {
        let bytes = self.bytes(at, 4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize)
    }

    fn text(&self, at: usize) -> Result<&'a str, ParseError> {
        let rest = self.0.get(at..).and_then(|rest| rest.split(|byte| *byte == 0).next());
        rest.and_then(|name| str::from_utf8(name).ok()).ok_or(ParseError::DamagedElf { offset: at })
    }

    /// Where the entries of a table are. The header has its offset, the size of an entry and their number at these
    /// places.
    fn table(&self, offset: usize, entry_size: usize, count: usize) -> Result<Vec<usize>, ParseError> {
        let (offset, size) = (self.word(offset)?, usize::from(self.half(entry_size)?));
        Ok((0..usize::from(self.half(count)?)).map(|i| offset + i * size).collect())
    }
}

fn hex(file: &[u8]) -> Result<Image, ParseError> {
    let mut contents = Contents::default();
    // What the address of a data record counts from.
    let mut base = 0;
    for (line, text) in (1..).zip(file.split(|byte| *byte == b'\n')) {
        let text = text.trim_ascii();
        if text.is_empty() {
            continue;
        }
        let digits = text.strip_prefix(b":").filter(|digits| digits.len() % 2 == 0);
        let byte =
            |pair: &[u8]| Some((char::from(pair[0]).to_digit(16)? * 16 + char::from(pair[1]).to_digit(16)?) as u8);
        let record = digits.and_then(|digits| digits.chunks(2).map(byte).collect::<Option<Vec<_>>>());
        let record = record.ok_or(ParseError::NotARecord { line })?;
        let [length, high, low, kind, data @ .., _] = &record[..] else {
            return Err(ParseError::RecordLength { line });
        };
        if usize::from(*length) != data.len() || matches!(kind, 2 | 4) && *length != 2 {
            return Err(ParseError::RecordLength { line });
        }
        if record.iter().fold(0, |sum: u8, byte| sum.wrapping_add(*byte)) != 0 {
            return Err(ParseError::Checksum { line });
        }
        let number = |bytes: &[u8]| bytes.iter().fold(0, |number, byte| number << 8 | usize::from(*byte));
        match *kind {
            0 => contents.add(base + number(&[*high, *low]), data)?,
            1 => {
                return Ok(Image {
                    segments: contents.segments(),
                    symbols: BTreeMap::new(),
                    functions: BTreeMap::new(),
                });
            }
            2 => base = number(data) << 4,
            4 => base = number(data) << 16,
            // Where the program starts. An 8051 starts at 0.
            3 | 5 => {}
            kind => return Err(ParseError::RecordType { line, kind }),
        }
    }
    Err(ParseError::NoEndRecord)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A section for `elf`: name, type, flags, address, contents and the address where they are loaded.
    type Section<'a> = (&'a str, u32, u32, u32, &'a [u8], u32);
    /// A symbol for `elf`: name, value, binding and type, section.
    type Symbol<'a> = (&'a str, u32, u8, u16);

    const PROGBITS: u32 = 1;
    const NOBITS: u32 = 8;
    const ALLOC: u32 = 2;
    const EXEC: u32 = 4;
    const ABSOLUTE: u16 = 0xfff1;
    const GLOBAL: u8 = 0x10;
    const OBJECT: u8 = 1;
    const FUNCTION: u8 = 2;

    /// An ELF file as the linker writes it: each section with contents has a segment of its own. `sections` have the
    /// numbers from 1 up.
    fn elf(sections: &[Section], symbols: &[Symbol]) -> Vec<u8> {
        let words = |words: &[u32]| words.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>();
        let strings = |names: &mut dyn Iterator<Item = &str>| {
            let (mut table, mut places) = (vec![0], vec![]);
            for name in names {
                places.push(table.len() as u32);
                table.extend(name.bytes().chain([0]));
            }
            (table, places)
        };
        let (names, name_at) = strings(&mut sections.iter().map(|s| s.0).chain([".symtab", ".strtab", ".shstrtab"]));
        let (symbol_names, symbol_name_at) = strings(&mut symbols.iter().map(|s| s.0));
        let mut symbol_table = vec![0; 16];
        for ((_, value, info, section), name) in symbols.iter().zip(symbol_name_at) {
            symbol_table.extend(words(&[name, *value, 0]));
            symbol_table.extend([*info, 0]);
            symbol_table.extend(section.to_le_bytes());
        }

        let mut contents = Vec::new();
        let start = 52 + 32 * sections.len();
        let (mut segments, mut headers) = (Vec::new(), vec![0; 40]);
        for ((_, kind, flags, address, bytes, load), name) in sections.iter().zip(&name_at) {
            let (offset, size) = ((start + contents.len()) as u32, bytes.len() as u32);
            let in_file = if *kind == NOBITS { 0 } else { size };
            segments.extend(words(&[1, offset, *address, *load, in_file, size, 0, 1]));
            headers.extend(words(&[*name, *kind, *flags, *address, offset, size, 0, 0, 1, 0]));
            contents.extend(&bytes[..in_file as usize]);
        }
        let n = sections.len();
        for (i, (kind, bytes, link)) in
            [(2, symbol_table, n + 2), (3, symbol_names, 0), (3, names, 0)].iter().enumerate()
        {
            let offset = (start + contents.len()) as u32;
            headers.extend(words(&[name_at[n + i], *kind, 0, 0, offset, bytes.len() as u32, *link as u32, 0, 1, 16]));
            contents.extend(bytes);
        }

        let mut file = b"\x7fELF\x01\x01\x01\0\0\0\0\0\0\0\0\0\x02\0\xa5\0\x01\0\0\0\0\0\0\0".to_vec();
        file.extend(words(&[52, (start + contents.len()) as u32, 0]));
        file.extend([52, 32, n as u16, 40, n as u16 + 4, n as u16 + 3].iter().flat_map(|half| half.to_le_bytes()));
        [file, segments, contents, headers].concat()
    }

    fn segments(file: &[u8]) -> Vec<(usize, Vec<u8>)> {
        Image::parse(file).unwrap().segments().map(|(address, bytes)| (address, bytes.to_vec())).collect()
    }

    #[test]
    fn elf_sections_go_to_their_load_address() {
        let file = elf(
            &[
                (".text", PROGBITS, ALLOC | EXEC, 0, &[1, 2, 3], 0),
                (".text.1", PROGBITS, ALLOC | EXEC, 0x1000, &[4, 5], 0x1000),
                (".data", PROGBITS, ALLOC, 1, &[6], 0x1002),
                (".bss", NOBITS, ALLOC, 2, &[0; 9], 2),
                (".comment", PROGBITS, 0, 0, b"text", 0),
            ],
            &[],
        );
        assert_eq!(segments(&file), [(0, vec![1, 2, 3]), (0x1000, vec![4, 5, 6])]);
    }

    #[test]
    fn symbols_by_name() {
        let file = elf(
            &[(".bss", NOBITS, ALLOC, 1, &[0; 9], 1)],
            &[
                ("unit.c", 0, 4, ABSOLUTE),
                ("_RNvC5hello5COUNT", 3, OBJECT, 1),
                ("twice", 5, OBJECT, 1),
                ("twice", 6, OBJECT, 1),
                ("both", 7, OBJECT, 1),
                ("both", 8, GLOBAL | OBJECT, 1),
                ("both", 9, OBJECT, 1),
                ("size", 0x1_0000, GLOBAL, ABSOLUTE),
                ("elsewhere", 0, GLOBAL, 0),
            ],
        );
        let image = Image::parse(&file).unwrap();
        let unknown = |name: &str| Err(SymbolError::Unknown { name: name.into() });
        for (name, expected) in [
            ("_RNvC5hello5COUNT", Ok(3)),
            // A global symbol counts more than local ones, as for the linker.
            ("both", Ok(8)),
            ("twice", Err(SymbolError::Ambiguous { name: "twice".into() })),
            ("size", Err(SymbolError::NotAnAddress { name: "size".into(), value: 0x1_0000 })),
            ("elsewhere", unknown("elsewhere")),
            ("unit.c", unknown("unit.c")),
            ("", unknown("")),
        ] {
            assert_eq!(image.symbol(name), expected);
        }
    }

    #[test]
    fn functions_by_address() {
        let file = elf(
            &[(".text", PROGBITS, ALLOC | EXEC, 2, &[0; 0x20], 2), (".bss", NOBITS, ALLOC, 4, &[0; 9], 4)],
            &[
                ("label", 6, 0, 1),
                ("main", 6, GLOBAL | FUNCTION, 1),
                ("same", 6, 0, 1),
                ("COUNT", 8, GLOBAL | OBJECT, 2),
            ],
        );
        let image = Image::parse(&file).unwrap();
        assert_eq!(
            [5, 6, 0x21, 0x22].map(|a| image.function_at(a)),
            [None, Some(("main", 0)), Some(("main", 0x1b)), None]
        );
    }

    #[test]
    fn hex() {
        let text = ":03000000020003F8\r\n:020003000405F2\n\n:0100100001EE\n:0400000500000000F7\n:00000001FF\nmore";
        assert_eq!(segments(text.as_bytes()), [(0, vec![2, 0, 3, 4, 5]), (0x10, vec![1])]);
        // The higher bits of the address: times 16, then times 0x10000.
        let text = ":020000021000EC\n:0100100001EE\n:020000040002F8\n:0100100001ee\n:00000001FF";
        assert_eq!(segments(text.as_bytes()), [(0x1_0010, vec![1]), (0x2_0010, vec![1])]);
    }

    #[test]
    fn program_memory_ends_at_16_mib() {
        assert_eq!(segments(b":0200000400FFFB\n:01FFFF000100\n:00000001FF"), [(0xff_ffff, vec![1])]);
    }

    #[test]
    fn debug_has_ranges_instead_of_contents() {
        let image = Image::parse(b":03000000020003F8\n:0100100001EE\n:00000001FF").unwrap();
        assert_eq!(format!("{image:?}"), "Image { segments: [0x0000..0x0003, 0x0010..0x0011], symbols: 0, .. }");
    }

    #[test]
    fn errors_say_what_is_wrong_and_where() {
        let good = elf(&[(".text", PROGBITS, ALLOC | EXEC, 0, &[1, 2, 3], 0)], &[("main", 0, GLOBAL, 1)]);
        let changed = |at: usize, value: u8| {
            let mut file = good.clone();
            file[at] = value;
            file
        };
        let headers = good.len() - 5 * 40;
        let twice = elf(&[(".text", PROGBITS, ALLOC, 0, &[1, 2], 0), (".data", PROGBITS, ALLOC, 1, &[3], 1)], &[]);
        use ParseError::*;
        for (file, error, message) in [
            (vec![], UnknownFormat, "neither an ELF file nor an Intel HEX file"),
            (b"MZ".to_vec(), UnknownFormat, "neither an ELF file nor an Intel HEX file"),
            (changed(18, 62), OtherProcessor { machine: 62 }, "an ELF file for another processor (machine 62)"),
            (changed(16, 1), NotLinked, "an ELF file that is not linked"),
            (changed(4, 2), DamagedElf { offset: 4 }, "the ELF file is damaged at byte 0x4"),
            (good[..40].to_vec(), DamagedElf { offset: 42 }, "the ELF file is damaged at byte 0x2a"),
            (good[..good.len() - 20].to_vec(), DamagedElf { offset: good.len() - 20 }, ""),
            // The section with the program is not in the segment.
            (changed(headers + 40 + 16, 0), DamagedElf { offset: headers + 40 }, ""),
            (twice, Overlap { address: 1 }, "two contents for program memory at 0x0001"),
            (b":0100000001FE\n".to_vec(), NoEndRecord, "the end of the HEX file is missing"),
            (b":0100000001FE\nx".to_vec(), NotARecord { line: 2 }, "line 2: not a record of Intel HEX"),
            (b":01000000 1FE".to_vec(), NotARecord { line: 1 }, ""),
            (b":010000000".to_vec(), NotARecord { line: 1 }, ""),
            (b":0100000001FF".to_vec(), Checksum { line: 1 }, "line 1: wrong checksum"),
            (b":0200000001FD".to_vec(), RecordLength { line: 1 }, "line 1: wrong length"),
            (b":00".to_vec(), RecordLength { line: 1 }, ""),
            (b":0100000401FA".to_vec(), RecordLength { line: 1 }, ""),
            (b":00000006FA".to_vec(), RecordType { line: 1, kind: 6 }, "line 1: unknown type 6"),
            (b":0100000001FE\n:0100000001FE\n:00000001FF".to_vec(), Overlap { address: 0 }, ""),
            (
                b":020000040100F9\n:0100000001FE\n:00000001FF".to_vec(),
                TooHigh { address: 0x100_0000 },
                "no 8051 has program memory at 0x1000000",
            ),
            (b":0200000400FFFB\n:02FFFF000101FE\n:00000001FF".to_vec(), TooHigh { address: 0xff_ffff }, ""),
        ] {
            let found = Image::parse(&file).unwrap_err();
            assert_eq!(found, error);
            assert!(message.is_empty() || found.to_string() == message, "{found}");
        }
    }

    #[test]
    fn errors_of_files_name_the_file() {
        let error = Image::read("no/such/file.elf").unwrap_err();
        assert_eq!(error.to_string(), "cannot read no/such/file.elf");
        assert!(matches!(&error, Error::Read { source, .. } if source.kind() == io::ErrorKind::NotFound));
        let here = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
        let error = Image::read(here).unwrap_err();
        assert_eq!(error.to_string(), format!("{here} is not a program for the 8051"));
        assert_eq!(error::Error::source(&error).unwrap().to_string(), "neither an ELF file nor an Intel HEX file");
    }
}
