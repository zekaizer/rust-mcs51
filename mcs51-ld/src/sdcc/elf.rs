//! Writes relocatable ELF files for the 8051.

pub const PROGBITS: u32 = 1;
pub const NOBITS: u32 = 8;
const SYMTAB: u32 = 2;
const STRTAB: u32 = 3;
const RELA: u32 = 4;

/// Flags of a section.
pub const WRITE: u32 = 1;
pub const ALLOC: u32 = 2;
pub const EXECUTE: u32 = 4;
const INFO_LINK: u32 = 0x40;

/// Types of relocations.
pub const R_8: u8 = 1;
pub const R_PCREL8: u8 = 3;
pub const R_11: u8 = 4;
pub const R_16_BE: u8 = 5;
pub const R_DPTR16: u8 = 6;
pub const R_LO8: u8 = 7;
pub const R_HI8: u8 = 8;

/// The memory model of SDCC among the settings in the file header. A linker rejects a file that differs from the others,
/// unless it has none.
pub const MODEL_SMALL: u32 = 0x0100_0000;
pub const MODEL_MEDIUM: u32 = 0x0200_0000;
pub const MODEL_LARGE: u32 = 0x0300_0000;

const EM_8051: u16 = 165;

pub struct Section {
    pub name: String,
    pub kind: u32,
    pub flags: u32,
    pub align: u32,
    pub size: u32,
    /// Empty for `NOBITS`.
    pub bytes: Vec<u8>,
    pub relocations: Vec<Relocation>,
}

pub struct Relocation {
    pub offset: u32,
    pub kind: u8,
    /// Index in the list for [`write`].
    pub symbol: usize,
    pub addend: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Symbol {
    name: String,
    /// Binding and type.
    info: u8,
    section: u16,
    value: u32,
    size: u32,
}

impl Symbol {
    const LOCAL: u8 = 0x00;
    const GLOBAL: u8 = 0x10;
    const WEAK: u8 = 0x20;
    const OBJECT: u8 = 1;
    const FUNCTION: u8 = 2;
    const SECTION: u8 = 3;
    const FILE: u8 = 4;
    const ABSOLUTE: u16 = 0xfff1;

    pub fn file(name: &str) -> Symbol {
        Symbol { name: name.into(), info: Self::FILE, section: Self::ABSOLUTE, value: 0, size: 0 }
    }

    /// `section` is the index in the list for [`write`].
    pub fn section(section: usize) -> Symbol {
        Symbol { name: String::new(), info: Self::SECTION, section: section as u16 + 1, value: 0, size: 0 }
    }

    /// The start of a section, for this program alone.
    pub fn mark(name: &str, section: usize) -> Symbol {
        Symbol { name: name.into(), info: Self::LOCAL, section: section as u16 + 1, value: 0, size: 0 }
    }

    pub fn outside(name: &str) -> Symbol {
        Symbol { name: name.into(), info: Self::GLOBAL, section: 0, value: 0, size: 0 }
    }

    /// Weak, as many objects define the same special function registers.
    pub fn number(name: &str, value: u32) -> Symbol {
        Symbol { name: name.into(), info: Self::WEAK, section: Self::ABSOLUTE, value, size: 0 }
    }

    pub fn defined(name: &str, section: usize, is_function: bool, value: u32, size: u32) -> Symbol {
        let kind = if is_function { Self::FUNCTION } else { Self::OBJECT };
        Symbol { name: name.into(), info: Self::GLOBAL | kind, section: section as u16 + 1, value, size }
    }

    #[cfg(test)]
    pub fn name(&self) -> &str {
        &self.name
    }

    fn is_local(&self) -> bool {
        self.info & 0xf0 == Self::LOCAL
    }
}

const HEADER: usize = 52;
const SECTION_HEADER: u16 = 40;
const SYMBOL: u32 = 16;
const RELOCATION: u32 = 12;

/// The local symbols come first, as ELF wants it. `flags` are the settings that the code depends on.
pub fn write(sections: &[Section], symbols: &[Symbol], flags: u32) -> Vec<u8> {
    let mut file = File { bytes: vec![0; HEADER], headers: vec![0; SECTION_HEADER.into()], names: vec![0] };
    for s in sections {
        let header = Header { kind: s.kind, flags: s.flags, size: s.size, align: s.align, ..Header::default() };
        file.section(&s.name, &s.bytes, header);
    }

    let relocated = sections.iter().enumerate().filter(|(_, s)| !s.relocations.is_empty());
    let table = 1 + sections.len() as u32 + relocated.clone().count() as u32;
    for (index, section) in relocated {
        let entry = |r: &Relocation| {
            // One more for the symbol without a name at the start.
            let info = (r.symbol as u32 + 1) << 8 | u32::from(r.kind);
            [r.offset, info, r.addend as u32].map(u32::to_le_bytes).concat()
        };
        let bytes = section.relocations.iter().flat_map(entry).collect::<Vec<_>>();
        let (size, info) = (bytes.len() as u32, index as u32 + 1);
        let header = Header { kind: RELA, flags: INFO_LINK, size, link: table, info, align: 4, entry: RELOCATION };
        file.section(&format!(".rela{}", section.name), &bytes, header);
    }

    let (mut strings, mut bytes) = (vec![0], vec![0; SYMBOL as usize]);
    for s in symbols {
        let name = if s.name.is_empty() { 0 } else { string(&mut strings, &s.name) };
        bytes.extend([name, s.value, s.size].map(u32::to_le_bytes).concat());
        bytes.extend([s.info, 0]);
        bytes.extend(s.section.to_le_bytes());
    }
    let locals = 1 + symbols.iter().take_while(|s| s.is_local()).count() as u32;
    let size = bytes.len() as u32;
    let header = Header { kind: SYMTAB, flags: 0, size, link: table + 1, info: locals, align: 4, entry: SYMBOL };
    file.section(".symtab", &bytes, header);
    file.strings(".strtab", &strings);
    file.finish(flags)
}

#[derive(Default)]
struct Header {
    kind: u32,
    flags: u32,
    size: u32,
    link: u32,
    info: u32,
    align: u32,
    entry: u32,
}

struct File {
    bytes: Vec<u8>,
    headers: Vec<u8>,
    /// Of the sections.
    names: Vec<u8>,
}

impl File {
    fn section(&mut self, name: &str, bytes: &[u8], header: Header) {
        self.bytes.resize(self.bytes.len().next_multiple_of(4), 0);
        let name = string(&mut self.names, name);
        let Header { kind, flags, size, link, info, align, entry } = header;
        let header = [name, kind, flags, 0, self.bytes.len() as u32, size, link, info, align, entry];
        self.headers.extend(header.map(u32::to_le_bytes).concat());
        self.bytes.extend(bytes);
    }

    fn strings(&mut self, name: &str, table: &[u8]) {
        let header = Header { kind: STRTAB, size: table.len() as u32, align: 1, ..Header::default() };
        self.section(name, table, header);
    }

    fn finish(mut self, flags: u32) -> Vec<u8> {
        // This section has its own name too.
        let mut names = self.names.clone();
        string(&mut names, ".shstrtab");
        self.strings(".shstrtab", &names);
        self.bytes.resize(self.bytes.len().next_multiple_of(4), 0);

        let count = (self.headers.len() / usize::from(SECTION_HEADER)) as u16;
        let headers = self.bytes.len() as u32;
        let mut header = b"\x7fELF\x01\x01\x01".to_vec();
        header.resize(16, 0);
        header.extend([1, EM_8051].map(u16::to_le_bytes).concat());
        header.extend([1, 0, 0, headers, flags].map(u32::to_le_bytes).concat());
        header.extend([HEADER as u16, 0, 0, SECTION_HEADER, count, count - 1].map(u16::to_le_bytes).concat());
        self.bytes[..HEADER].copy_from_slice(&header);
        self.bytes.extend(self.headers);
        self.bytes
    }
}

/// Adds `text` to a table and returns its place there.
fn string(table: &mut Vec<u8>, text: &str) -> u32 {
    let at = table.len() as u32;
    table.extend(text.bytes());
    table.push(0);
    at
}
