//! The variables of C in the linked program, for the question whether two contexts use the same ones.

use std::collections::BTreeMap;

use super::object::Part;
use super::rel::Memory;

/// A byte of internal RAM, a bit, or a byte of XDATA or CODE.
pub type Place = (Memory, u16);

/// Where the sections of the objects of SDCC are.
#[derive(Default)]
pub struct Layout {
    /// By the place where they begin.
    sections: BTreeMap<Place, Section>,
    /// The variables whose address code contains, by the place of that address in CODE. An address in two halves has two
    /// entries.
    addresses: BTreeMap<u16, Place>,
}

pub struct Section {
    /// The name of the object.
    pub object: String,
    /// The object comes from a C compiler, not from an assembler.
    pub is_c: bool,
    size: u32,
    is_overlay: bool,
    symbols: BTreeMap<u16, bool>,
}

/// What a function has at a fixed place. A variable that other objects can name is none of these, as it is no local.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Variable {
    /// In the bytes from this address on, which several functions use for their parameters and locals.
    Overlay(u16),
    Parameter(Place),
    /// A local or a static variable. An object does not tell them apart.
    Unnamed(Place),
}

impl Layout {
    /// Adds the sections of an object. `address` finds the symbols at their beginning, if they are in the program.
    pub fn add(&mut self, object: &str, is_c: bool, parts: &[Part], address: impl Fn(&str) -> Option<u32>) {
        let starts = parts.iter().map(|part| address(&part.mark).filter(|_| part.size > 0)).collect::<Vec<_>>();
        for (part, start) in parts.iter().zip(&starts) {
            let Some(start) = *start else { continue };
            // The initial values of variables have relocations as well, and their addresses are those of another memory.
            for (at, target, offset) in part.variables.iter().filter(|_| part.memory == Memory::Code) {
                if let Some(target_start) = starts[*target] {
                    let variable = (parts[*target].memory, (target_start + offset) as u16);
                    self.addresses.insert((start + at) as u16, variable);
                }
            }
            let symbols = part.symbols.iter().map(|(at, is_parameter)| ((start + at) as u16, *is_parameter));
            let section = Section {
                object: object.into(),
                is_c,
                size: part.size,
                is_overlay: part.is_overlay,
                symbols: symbols.collect(),
            };
            self.sections.insert((part.memory, start as u16), section);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.sections.is_empty()
    }

    fn section(&self, (memory, address): Place) -> Option<(u16, &Section)> {
        let (&(_, start), section) = self.sections.range((memory, 0)..=(memory, address)).next_back()?;
        (u32::from(address - start) < section.size).then_some((start, section))
    }

    /// The section with the instruction at `address`. `None` for code that does not come from SDCC.
    pub fn code(&self, address: u16) -> Option<&Section> {
        self.section((Memory::Code, address)).map(|(_, section)| section)
    }

    pub fn variable(&self, place: Place) -> Option<Variable> {
        let (start, section) = self.section(place)?;
        match section.symbols.get(&place.1) {
            _ if section.is_overlay => Some(Variable::Overlay(start)),
            Some(true) => Some(Variable::Parameter(place)),
            Some(false) => None,
            None => Some(Variable::Unnamed(place)),
        }
    }

    /// The variable whose address, or a half of it, is the byte at `address` in CODE.
    pub fn address_of(&self, address: u16) -> Option<Place> {
        self.addresses.get(&address).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_code_has_addresses_of_variables() {
        let part = |mark: &str, memory, variables| Part {
            mark: mark.into(),
            memory,
            size: 0x10,
            is_overlay: false,
            symbols: Vec::new(),
            variables,
        };
        let parts = [
            part("code", Memory::Code, vec![(1, 2, 0)]),
            // A pointer with an initial value.
            part("initialized", Memory::Xdata, vec![(2, 2, 0)]),
            part("variables", Memory::Data, vec![]),
        ];
        let mut layout = Layout::default();
        layout.add("a.rel", true, &parts, |mark| Some(if mark == "variables" { 0x50 } else { 0x20 }));
        assert_eq!(layout.address_of(0x21), Some((Memory::Data, 0x50)));
        assert_eq!(layout.address_of(0x22), None);
    }
}
