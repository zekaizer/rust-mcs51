//! The link map of `ld.lld`. It has the names of Rust as the programmer wrote them, and it is there even if the program
//! does not fit.

use std::collections::BTreeMap;

use crate::sdcc::MARK;

/// A line of the map about a part of the program.
struct Entry<'a> {
    address: u32,
    size: u32,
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
    let mut numbers = numbers.split_whitespace().map_while(|number| u32::from_str_radix(number, 16).ok());
    Some(Entry {
        address: numbers.next()?,
        size: numbers.nth(1)?,
        memory: memory.trim_end(),
        name: name.strip_prefix(INDENTATION).map_or(Name::Input(name), Name::Symbol),
    })
}

/// The variables in `memory`, called as in the map, and their sizes. The largest come first.
pub fn variables<'a>(map: &'a str, memory: &str) -> Vec<(&'a str, u32)> {
    let variable = |entry: Entry<'a>| match entry.name {
        Name::Symbol(name) if entry.memory == memory && entry.size > 0 => Some((name, entry.size)),
        _ => None,
    };
    let mut found = map.lines().filter_map(entry).filter_map(variable).collect::<Vec<_>>();
    found.sort_by_key(|(_, size)| std::cmp::Reverse(*size));
    found
}

/// The names of functions by address. Code without a symbol has the name of its section. The last one is what messages use.
pub struct Names(BTreeMap<u32, Vec<String>>);

impl Names {
    pub fn parse(map: &str) -> Names {
        let mut names = BTreeMap::<_, Vec<_>>::new();
        for entry in map.lines().filter_map(entry).filter(|entry| entry.memory == "CODE") {
            let name = match entry.name {
                // Labels within functions, and what this program adds to objects of SDCC.
                Name::Symbol(symbol) if symbol.starts_with(".L") || symbol.starts_with(MARK) => continue,
                Name::Symbol(symbol) => symbol,
                Name::Input(input) => match input.rsplit_once(":(") {
                    Some((_, section)) => section.trim_end_matches(')'),
                    None => continue,
                },
            };
            names.entry(entry.address).or_default().push(name.to_string());
        }
        Names(names)
    }

    /// Names a function that the map does not have. If it has one there, messages use that.
    pub fn add(&mut self, address: u16, name: String) {
        self.0.entry(address.into()).or_default().insert(0, name);
    }

    /// The places that have this name.
    pub fn find(&self, name: &str) -> impl Iterator<Item = u16> {
        self.0.iter().filter(move |(_, names)| names.iter().any(|other| other == name)).map(|(at, _)| *at as u16)
    }

    /// Where each function with a symbol begins.
    pub fn functions(&self) -> impl Iterator<Item = u16> {
        self.0.keys().map(|address| *address as u16)
    }

    /// Whether something with a name begins at `address`.
    pub fn has(&self, address: u16) -> bool {
        self.0.contains_key(&address.into())
    }

    /// The function with the instruction at `address`.
    pub fn at(&self, address: u16) -> &str {
        self.before(address).map_or("?", |(_, name)| name)
    }

    /// The same, and where it begins.
    pub fn before(&self, address: u16) -> Option<(u16, &str)> {
        self.0.range(..=u32::from(address)).next_back().map(|(start, names)| (*start as u16, &*names[names.len() - 1]))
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
       6        6       12     1 CODE                         alias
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
        for name in ["demo::parse::<u8, 3>", "alias"] {
            assert_eq!(names.find(name).collect::<Vec<_>>(), [0x06]);
        }
    }

    #[test]
    fn a_name_that_the_map_does_not_have() {
        let mut names = Names::parse("      18       18        3     1 CODE                         delay");
        [0x18, 0x4400].into_iter().for_each(|address| names.add(address, "a ROM".into()));
        assert_eq!([0x18, 0x43ff, 0x4400].map(|address| names.at(address)), ["delay", "delay", "a ROM"]);
    }

    #[test]
    fn variables_by_size() {
        let map = "     VMA      LMA     Size Align Memory       Out     In      Symbol
       3        3       81     1 CODE         .text
      37       37       4d     1 CODE                         main
       8       84       15     1 internal RAM .iram.data
       8       84       14     1 internal RAM         app.o:(.mcs51.data2.init.VALUES)
       8       84       14     1 internal RAM                 app::VALUES
      1c       98        0     1 internal RAM         __mcs51_iram_0_end = .
      48       48       3c     1 internal RAM         app.o:(.mcs51.data2.bss.BUFFER)
      48       48       3c     1 internal RAM                 <app::Buffer as Default>::BUFFER
       0        0       91     1              .comment
";
        assert_eq!(variables(map, "internal RAM"), [("<app::Buffer as Default>::BUFFER", 60), ("app::VALUES", 20)]);
        assert_eq!(variables(map, "XDATA"), []);
    }
}
