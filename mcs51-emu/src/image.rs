use std::collections::BTreeMap;

/// A linked program.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Image {
    /// The parts of program memory it fills: address and contents.
    pub segments: Vec<(usize, Vec<u8>)>,
    /// The addresses of its symbols by name, in whichever memory each one is. Empty if the file has none.
    pub symbols: BTreeMap<String, u16>,
}

impl Image {
    /// Reads an ELF file or an Intel HEX file, whichever `file` holds.
    pub fn parse(_file: &[u8]) -> Result<Image, String> {
        Err("not implemented".into())
    }

    /// The program `bytes` at `address`.
    pub fn from_binary(address: usize, bytes: &[u8]) -> Image {
        Image { segments: vec![(address, bytes.to_vec())], symbols: BTreeMap::new() }
    }
}
