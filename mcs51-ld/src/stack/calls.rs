//! Where calls through pointers go. The machine code does not show it, so the compiler and the linker say it.
//!
//! The compiler writes the section `.mcs51.calls`. Each record is an address, two bytes with the low one first, and a
//! text that ends with a zero: `function i16(i8)` for a function, `call i16(i8)` for each signature that the
//! `jmp @a+dptr` at the address is used for. Signatures are equal if the same registers and stack bytes hold the same
//! types. [`Elf::address_taken`] comes from the linker.

use std::collections::HashMap;

use super::search::Pointers;
use crate::elf::Elf;

/// A call can reach the functions with its signature whose address the program takes. A function from an assembler has
/// no signature here, so it can be the target of each call. `None` if the section is damaged.
///
/// A pointer to a function with another signature, or one made from a number at run time, goes unnoticed.
pub fn pointers(elf: &Elf) -> Option<Pointers> {
    // Functions without code share the address of the next one.
    let mut functions = HashMap::<u16, Vec<&str>>::new();
    let mut calls = Vec::new();
    let mut rest = &elf.calls[..];
    while !rest.is_empty() {
        let (address, record) = rest.split_first_chunk()?;
        let (text, next) = record.split_at(record.iter().position(|byte| *byte == 0)?);
        rest = &next[1..];
        let address = u16::from_le_bytes(*address);
        match str::from_utf8(text).ok()?.split_once(' ')? {
            ("function", signature) => functions.entry(address).or_default().push(signature),
            ("call", signature) => calls.push((address, signature)),
            _ => return None,
        }
    }

    let mut pointers = Pointers::new();
    for (address, signature) in calls {
        let fits = |function: &&u16| functions.get(function).is_none_or(|known| known.contains(&signature));
        let targets = elf.address_taken.iter().filter(fits);
        pointers.entry(address).or_default().extend(targets);
    }
    Some(pointers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_reaches_the_functions_with_its_signature_and_those_without_any() {
        let record = |address: u16, text: &str| [&address.to_le_bytes(), text.as_bytes(), &[0]].concat();
        let calls = [
            record(0x100, "function void(i8)"),
            record(0x200, "function void(i16)"),
            record(0x300, "function void(i8)"),
            record(0x309, "call void(i8)"),
            record(0x409, "call void(i16)"),
            record(0x409, "call void()"),
            record(0x509, "call i8()"),
        ];
        let elf = |taken: &[u16]| Elf { calls: calls.concat(), address_taken: taken.to_vec(), ..Elf::default() };
        let expected = |targets: [&[u16]; 3]| {
            let each = [0x309, 0x409, 0x509].into_iter().zip(targets);
            Some(each.map(|(call, targets)| (call, targets.iter().copied().collect())).collect::<Pointers>())
        };
        assert_eq!(pointers(&elf(&[0x100, 0x200])), expected([&[0x100], &[0x200], &[]]));
        assert_eq!(pointers(&elf(&[0x200, 0x600])), expected([&[0x600], &[0x200, 0x600], &[0x600]]));
    }

    #[test]
    fn a_damaged_section_says_nothing() {
        for calls in [&b"\x00"[..], b"\x00\x01call i8()", b"\x00\x01jump i8()\0"] {
            assert_eq!(pointers(&Elf { calls: calls.to_vec(), ..Elf::default() }), None);
        }
    }
}
