//! What the output files need from the ELF file that `ld.lld` wrote.

use std::collections::BTreeMap;

pub struct Section {
    pub name: String,
    pub address: u32,
    pub size: u32,
}

/// Bytes at a place in CODE.
pub struct Chunk {
    pub address: u32,
    pub bytes: Vec<u8>,
}

#[derive(Default)]
pub struct Elf {
    /// The sections that take memory.
    pub sections: Vec<Section>,
    /// The contents of CODE, by address.
    pub code: Vec<Chunk>,
    /// The first instruction.
    pub entry: u16,
    /// The functions whose address the program uses for more than a call or a jump, as our `ld.lld` marks them.
    pub address_taken: Vec<u16>,
    /// The symbols of the linker script, of the runtime library and at the sections of SDCC, whose names begin with
    /// `__mcs51_`.
    pub symbols: BTreeMap<String, u32>,
    /// What the compiler says about calls through pointers, see [`crate::stack`].
    pub calls: Vec<u8>,
    /// The names of the source files that the objects in the program give.
    pub files: Vec<String>,
}

const CALLS: &str = ".mcs51.calls";
const PT_LOAD: u32 = 1;
const SHF_ALLOC: u32 = 2;
const SHT_SYMTAB: u32 = 2;
const SHT_NOBITS: u32 = 8;
/// The type of the symbols for `address_taken`, the first one for the use of a processor.
const STT_MCS51_ADDRESS: u8 = 13;
const STT_FILE: u8 = 4;

impl Elf {
    /// Reads a 32-bit little-endian ELF file. `None` if it is something else or damaged.
    pub fn parse(file: &[u8]) -> Option<Elf> {
        if file.get(..6)? != b"\x7fELF\x01\x01" {
            return None;
        }
        let u16_at = |at: u32| Some(u16::from_le_bytes(file.get(at as usize..)?.first_chunk().copied()?));
        let u32_at = |at: u32| Some(u32::from_le_bytes(file.get(at as usize..)?.first_chunk().copied()?));
        let table = |offset, entry_size, count| {
            let (offset, size) = (u32_at(offset)?, u32::from(u16_at(entry_size)?));
            Some((0..u32::from(u16_at(count)?)).map(move |i| offset + i * size))
        };

        // Where a segment is in the file, and at which address in CODE. The address of a section is where it is used.
        let mut segments = Vec::new();
        for header in table(28, 42, 44)? {
            if u32_at(header)? == PT_LOAD {
                let (offset, size) = (u32_at(header + 4)?, u32_at(header + 16)?);
                segments.push((offset..offset + size, u32_at(header + 12)?));
            }
        }

        let headers = table(32, 46, 48)?.collect::<Vec<_>>();
        let text_at = |at: u32| {
            let text = file.get(at as usize..)?;
            Some(String::from_utf8_lossy(&text[..text.iter().position(|b| *b == 0)?]).into_owned())
        };
        let names = u32_at(headers.get(usize::from(u16_at(50)?))? + 16)?;
        let (mut sections, mut code) = (Vec::new(), Vec::new());
        let (mut address_taken, mut symbols, mut calls) = (Vec::new(), BTreeMap::new(), Vec::new());
        let mut files = Vec::new();
        for &header in &headers {
            let size = u32_at(header + 20)?;
            let name = text_at(names + u32_at(header)?)?;
            let contents = || file.get(u32_at(header + 16)? as usize..)?.get(..size as usize);
            if u32_at(header + 4)? == SHT_SYMTAB {
                let (table, _) = contents()?.as_chunks::<16>();
                let marks = table.iter().filter(|symbol| symbol[12] & 15 == STT_MCS51_ADDRESS);
                address_taken.extend(marks.map(|symbol| u16::from_le_bytes([symbol[4], symbol[5]])));

                let names = u32_at(headers.get(u32_at(header + 24)? as usize)? + 16)?;
                for symbol in table {
                    let [name, value] = [0, 4].map(|at| u32::from_le_bytes(std::array::from_fn(|i| symbol[at + i])));
                    let name = text_at(names + name)?;
                    if symbol[12] & 15 == STT_FILE {
                        files.push(name);
                    } else if name.starts_with("__mcs51_") {
                        symbols.insert(name, value);
                    }
                }
            }
            if name == CALLS {
                calls = contents()?.to_vec();
            }
            if u32_at(header + 8)? & SHF_ALLOC == 0 || size == 0 {
                continue;
            }
            sections.push(Section { name, address: u32_at(header + 12)?, size });
            if u32_at(header + 4)? != SHT_NOBITS {
                let offset = u32_at(header + 16)?;
                let (place, address) = segments.iter().find(|(place, _)| place.contains(&offset))?;
                let bytes = contents()?.to_vec();
                code.push(Chunk { address: address + offset - place.start, bytes });
            }
        }
        code.sort_by_key(|c| c.address);
        Some(Elf { sections, code, entry: u32_at(24)? as u16, address_taken, symbols, calls, files })
    }
}
