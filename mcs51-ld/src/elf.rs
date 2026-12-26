//! What the output files need from the ELF file that `ld.lld` wrote.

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

pub struct Elf {
    /// The sections that take memory.
    pub sections: Vec<Section>,
    /// The contents of CODE, by address.
    pub code: Vec<Chunk>,
}

const PT_LOAD: u32 = 1;
const SHF_ALLOC: u32 = 2;
const SHT_NOBITS: u32 = 8;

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
        let names = u32_at(headers.get(usize::from(u16_at(50)?))? + 16)?;
        let (mut sections, mut code) = (Vec::new(), Vec::new());
        for header in headers {
            let size = u32_at(header + 20)?;
            if u32_at(header + 8)? & SHF_ALLOC == 0 || size == 0 {
                continue;
            }
            let name = file.get((names + u32_at(header)?) as usize..)?;
            let name = String::from_utf8_lossy(&name[..name.iter().position(|b| *b == 0)?]).into_owned();
            sections.push(Section { name, address: u32_at(header + 12)?, size });
            if u32_at(header + 4)? != SHT_NOBITS {
                let offset = u32_at(header + 16)?;
                let (place, address) = segments.iter().find(|(place, _)| place.contains(&offset))?;
                let bytes = file.get(offset as usize..)?.get(..size as usize)?.to_vec();
                code.push(Chunk { address: address + offset - place.start, bytes });
            }
        }
        code.sort_by_key(|c| c.address);
        Some(Elf { sections, code })
    }
}
