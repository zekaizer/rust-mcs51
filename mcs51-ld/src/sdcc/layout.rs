//! The variables of C in the linked program, for the question whether two functions use the same ones.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::object::Part;
use super::rel::Memory;
use crate::profile::Span;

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
    /// The functions that code passes arguments to in variables of another object, by their symbols.
    pub called: BTreeSet<String>,
    /// The variable `_bp`. A function with its locals on the stack finds them through it.
    pub frame_pointer: Option<Place>,
    /// The bytes that several objects share.
    pub shared: Option<Shared>,
}

/// Bytes with the variables of several objects, one over the other. An address there does not say whose variable it is, but
/// the relocations do.
pub struct Shared {
    pub place: Span,
    pub objects: Vec<Sharing>,
    /// What the places in CODE that have the address of a variable stand for.
    targets: BTreeMap<u16, Target>,
    /// The object with each symbol there, and the address.
    names: HashMap<String, (usize, u16)>,
}

/// An object with variables among the shared bytes.
pub struct Sharing {
    pub name: String,
    is_c: bool,
    place: Span,
    /// The first bytes of the parameters, by the address of the function. A `static` one has no symbols.
    functions: BTreeMap<u16, Vec<u16>>,
}

enum Target {
    Variable(usize, u16),
    /// Of any object.
    Symbol(String),
}

pub struct Section {
    /// The name of the object.
    pub object: String,
    /// The object comes from a C compiler, not from an assembler.
    pub is_c: bool,
    size: u32,
    is_overlay: bool,
    /// The symbols, and whether each is a parameter.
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

/// The function that has this symbol for a parameter. SDCC calls those of `f` after the first one `_f_PARM_2` and so on.
pub fn function(parameter: &str) -> Option<&str> {
    let (function, number) = parameter.rsplit_once("_PARM_")?;
    number.parse::<u8>().is_ok().then_some(function)
}

impl Layout {
    /// For objects that share the bytes of `shared`, if they do.
    pub fn new(shared: Option<Span>) -> Layout {
        let shared =
            shared.map(|place| Shared { place, objects: Vec::new(), targets: BTreeMap::new(), names: HashMap::new() });
        Layout { shared, ..Layout::default() }
    }

    /// Adds the sections of an object. `address` finds the symbols at their beginning, if they are in the program.
    pub fn add(&mut self, object: &str, is_c: bool, parts: &[Part], address: impl Fn(&str) -> Option<u32>) {
        let starts = parts.iter().map(|part| address(&part.mark).filter(|_| part.size > 0)).collect::<Vec<_>>();
        for (part, start) in parts.iter().zip(&starts) {
            let Some(start) = *start else { continue };
            // The initial values of variables have relocations as well, and their addresses are those of another memory.
            let is_code = part.memory == Memory::Code;
            for (at, target, offset) in part.variables.iter().filter(|_| is_code) {
                let Some(target_start) = starts[*target] else { continue };
                let (at, address) = ((start + at) as u16, (target_start + offset) as u16);
                self.addresses.insert(at, (parts[*target].memory, address));
                if let Some(shared) = self.shared.as_mut().filter(|_| parts[*target].is_shared()) {
                    // An object has one such part, which is added below.
                    shared.targets.insert(at, Target::Variable(shared.objects.len(), address));
                }
            }
            let functions = part.outside.iter().filter(|_| is_code).filter_map(|(_, name)| function(name));
            self.called.extend(functions.map(String::from));
            if let Some(shared) = self.shared.as_mut().filter(|_| is_code) {
                let symbols = part.outside.iter().map(|(at, name)| ((start + at) as u16, Target::Symbol(name.clone())));
                shared.targets.extend(symbols);
            }
            let pointer = part.symbols.iter().find(|(_, name)| part.memory == Memory::Data && name == "_bp");
            self.frame_pointer = self.frame_pointer.or(pointer.map(|(at, _)| (Memory::Data, (start + at) as u16)));
            let symbols = part.symbols.iter().map(|(at, name)| ((start + at) as u16, function(name).is_some()));
            let section = Section {
                object: object.into(),
                is_c,
                size: part.size,
                is_overlay: part.is_overlay,
                symbols: symbols.collect(),
            };
            self.sections.insert((part.memory, start as u16), section);
        }

        let Some(shared) = &mut self.shared else { return };
        for (part, start) in parts.iter().zip(&starts).filter(|(part, _)| part.is_shared()) {
            let Some(start) = *start else { continue };
            let symbols = part.symbols.iter().map(|(at, name)| (name, (start + at) as u16));
            let code = parts.iter().zip(&starts).filter(|(part, _)| part.memory == Memory::Code);
            let code = code.filter_map(|(part, start)| Some((&part.symbols, (*start)?)));
            let names = code.flat_map(|(symbols, start)| symbols.iter().map(move |(at, name)| (start + at, name)));
            let functions = names.map(|(address, name)| {
                let own = symbols.clone().filter(|(symbol, _)| function(symbol) == Some(name));
                let mut parameters = own.map(|(_, address)| address).collect::<Vec<_>>();
                parameters.sort_unstable();
                (address as u16, parameters)
            });
            let index = shared.objects.len();
            shared.objects.push(Sharing {
                name: short(object).into(),
                is_c,
                place: Span::new(start, start + part.size),
                functions: functions.collect(),
            });
            shared.names.extend(symbols.map(|(name, address)| (name.clone(), (index, address))));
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
        if let Some(shared) = self.shared.as_ref().filter(|shared| shared.has(place)) {
            return Some(Variable::Overlay(shared.place.start as u16));
        }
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

impl Shared {
    pub fn has(&self, (memory, address): Place) -> bool {
        memory == Memory::Data && has(self.place, address)
    }

    /// The variable whose address, or a half of it, is at this place in CODE: the index of its object, and the address. For
    /// a variable of another object than the one with the code, the address is that of its symbol.
    pub fn target(&self, code: u16) -> Option<(usize, u16)> {
        match self.targets.get(&code)? {
            Target::Variable(object, address) => Some((*object, *address)),
            Target::Symbol(name) => self.names.get(name).copied(),
        }
    }
}

/// Bytes of the largest parameter. SDCC gives a structure a place outside of `OSEG`.
const LARGEST: u16 = 8;

impl Sharing {
    /// Whether what this byte has when `function` begins can come from its caller. A local of C has nothing then.
    pub fn is_passed(&self, function: u16, address: u16) -> bool {
        // Nothing says how large the last parameter is.
        let has = |parameters: &Vec<u16>| parameters.iter().any(|first| (*first..first + LARGEST).contains(&address));
        !self.is_c || self.functions.get(&function).is_none_or(has)
    }

    /// Whether a pointer to `variable` can reach the byte at `address`.
    pub fn reaches(&self, variable: u16, address: u16) -> bool {
        variable <= address && has(self.place, address)
    }

    /// Whether the code at `at` can take the address of `variable` to read what a caller has put there. An array behind
    /// the parameters looks the same as the second byte of the last one, but it gets its values in the function.
    pub fn is_parameter(&self, at: u16, variable: u16) -> bool {
        let function = self.functions.range(..=at).next_back();
        let has = |parameters: &Vec<u16>| parameters.first() <= Some(&variable) && Some(&variable) <= parameters.last();
        !self.is_c || function.is_some_and(|(_, parameters)| has(parameters))
    }
}

fn has(place: Span, address: u16) -> bool {
    (place.start..place.end).contains(&address.into())
}

/// The name of an object without its folder.
pub fn short(object: &str) -> &str {
    object.rsplit('/').next().unwrap_or(object)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frame_pointer_has_a_name() {
        let part = |name: &str, memory| Part {
            section: String::new(),
            mark: name.into(),
            memory,
            size: 4,
            is_overlay: false,
            symbols: vec![(3, name.into())],
            variables: Vec::new(),
            outside: Vec::new(),
        };
        let place = |parts: &[Part]| {
            let mut layout = Layout::default();
            layout.add("_bp.rel", true, parts, |_| Some(0x50));
            layout.frame_pointer
        };
        assert_eq!(place(&[part("_x", Memory::Data), part("_bp", Memory::Code)]), None);
        assert_eq!(place(&[part("_x", Memory::Data), part("_bp", Memory::Data)]), Some((Memory::Data, 0x53)));
    }

    #[test]
    fn only_code_has_addresses_of_variables() {
        let part = |mark: &str, memory, variables| Part {
            section: String::new(),
            mark: mark.into(),
            memory,
            size: 0x10,
            is_overlay: false,
            symbols: Vec::new(),
            variables,
            outside: Vec::new(),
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
