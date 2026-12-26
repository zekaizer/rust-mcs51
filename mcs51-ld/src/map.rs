//! The link map of `ld.lld`. It has the names of Rust as the programmer wrote them.

use std::collections::BTreeMap;

/// A line of the map about a part of the program.
struct Entry<'a> {
    address: u32,
    memory: &'a str,
    name: Name<'a>,
}

enum Name<'a> {
    /// `file.o:(.text.section)`, or an assignment of the linker script.
    Input(&'a str),
    Symbol(&'a str),
}

/// The columns are VMA, LMA, Size, Align, Memory and three more, `Out`, `In` and `Symbol`, for names at different
/// indentation. This leaves out the lines with a name in `Out`.
fn entry(line: &str) -> Option<Entry<'_>> {
    const NUMBERS: usize = 33;
    const MEMORY: usize = 13;
    const INDENTATION: &str = "        ";
    let (numbers, rest) = line.split_at_checked(NUMBERS)?;
    let (memory, name) = rest.split_at_checked(MEMORY)?;
    let name = name.strip_prefix(INDENTATION)?;
    Some(Entry {
        address: u32::from_str_radix(numbers.split_whitespace().next()?, 16).ok()?,
        memory: memory.trim_end(),
        name: name.strip_prefix(INDENTATION).map_or(Name::Input(name), Name::Symbol),
    })
}

/// The names of functions by address. Code without a symbol has the name of its section.
pub struct Names(BTreeMap<u32, String>);

impl Names {
    pub fn parse(map: &str) -> Names {
        let mut names = BTreeMap::new();
        for entry in map.lines().filter_map(entry).filter(|entry| entry.memory == "CODE") {
            let name = match entry.name {
                // Labels within functions.
                Name::Symbol(symbol) if symbol.starts_with(".L") => continue,
                Name::Symbol(symbol) => symbol,
                Name::Input(input) => match input.rsplit_once(":(") {
                    Some((_, section)) => section.trim_end_matches(')'),
                    None => continue,
                },
            };
            names.insert(entry.address, name.to_string());
        }
        Names(names)
    }

    /// The function with the instruction at `address`.
    pub fn at(&self, address: u16) -> &str {
        self.0.range(..=u32::from(address)).next_back().map_or("?", |(_, name)| name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_symbol_before_an_address_names_it() {
        let names = Names::parse(
            "     VMA      LMA     Size Align Memory       Out     In      Symbol
       0        0       1b     1 CODE         .text
       0        0        3     1                      __mcs51_start = .
       0        0        3     1 CODE                 startup.o:(.mcs51.start.stack)
       3        3        3     1 CODE                 startup.o:(.mcs51.start.main)
       6        6       12     1 CODE                 demo.elf.lto.o:(.text._RNvC4demo5parse)
       6        6       12     1 CODE                         demo::parse::<u8, 3>
      10       10        0     1 CODE                         .L0 
      18       18        3     1 CODE                 delay.o:(.text)
      18       18        0     1 CODE                         delay
      1b        0        1     1 CODE                 __mcs51_data_end = .;
      1a        0        1     1 XDATA                        demo::STATE
",
        );
        for (address, name) in [
            (0x02, ".mcs51.start.stack"),
            (0x03, ".mcs51.start.main"),
            (0x06, "demo::parse::<u8, 3>"),
            (0x17, "demo::parse::<u8, 3>"),
            (0x1c, "delay"),
        ] {
            assert_eq!(names.at(address), name);
        }
    }
}
