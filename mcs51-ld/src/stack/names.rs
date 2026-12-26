//! The names of functions, from the map of the linker. It has the names of Rust as the programmer wrote them.

use std::collections::BTreeMap;

/// Where the memory and the name of a section are in a line of the map. The name of a symbol is 8 columns further on.
const MEMORY: usize = 33;
const SECTION: usize = MEMORY + 13 + 8;

/// By address. Code without a symbol has the name of its section.
pub struct Names(BTreeMap<u16, String>);

impl Names {
    pub fn parse(map: &str) -> Names {
        let mut names = BTreeMap::new();
        for line in map.lines().filter(|line| line.get(MEMORY..).is_some_and(|rest| rest.starts_with("CODE"))) {
            let address = line.get(..8).and_then(|digits| u16::from_str_radix(digits.trim_start(), 16).ok());
            let name = line.get(SECTION..).filter(|_| line[MEMORY + 4..SECTION].trim().is_empty());
            let (Some(address), Some(name)) = (address, name) else { continue };
            match (name.strip_prefix("        "), name.rsplit_once(":(")) {
                // Labels within functions.
                (Some(symbol), _) if symbol.starts_with(".L") => {}
                (Some(symbol), _) => _ = names.insert(address, symbol.to_string()),
                // file.o:(.text.section)
                (None, Some((_, section))) => {
                    names.insert(address, section.trim_end_matches(')').to_string());
                }
                // An assignment of the linker script.
                (None, None) => {}
            }
        }
        Names(names)
    }

    /// The function with the instruction at `address`.
    pub fn at(&self, address: u16) -> &str {
        self.0.range(..=address).next_back().map_or("?", |(_, name)| name)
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
