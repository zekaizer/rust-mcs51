//! What the machine code does not show: where calls through pointers go, where tasks begin and which functions change
//! the stack. The compiler and the linker say it.
//!
//! The section `.mcs51.calls` has records from the compiler and from assembly. Each is an address, two bytes with the
//! low one first, and a text that ends with a zero. `docs/contexts.md` lists the texts for code that runs at the same
//! time, or more than once at a time. The other two are `function i16(i8)` for a function and `call i16(i8)` for each
//! signature that the `jmp @a+dptr` or `ret` at the address is used for. Signatures are equal if the same registers and
//! stack bytes hold the same types; those with the calling convention of SDCC begin with `sdcc`.
//! [`Elf::address_taken`] comes from the linker.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::search::Pointers;
use crate::elf::Elf;

#[derive(Debug, Default, PartialEq)]
pub struct Records {
    pub pointers: Pointers,
    /// The first function of each task, by the name of the task.
    pub tasks: BTreeMap<String, u16>,
    /// The functions that the entry of an interrupt calls which is assembly or outside of the image, with their names.
    pub interrupts: BTreeSet<(String, u16)>,
    /// The functions that change to the stack of another task, with the bytes in use on the old one at that moment. The
    /// return address is a part of them.
    pub switches: HashMap<u16, u8>,
    /// The functions with locals on the stack because they can be active more than once: the address, the bytes and why.
    pub locals: BTreeSet<(u16, u16, String)>,
    /// The functions that a call without a record can reach. The code of SDCC has only such calls.
    pub unlisted: BTreeSet<u16>,
    /// The functions outside of the image that the profile lists, with the bytes that each needs besides its return
    /// address.
    pub outside: HashMap<u16, u8>,
}

/// Code without records can call the functions with this signature. All others need our calling convention.
fn is_plain(signature: &str) -> bool {
    signature == "void()" || signature.starts_with("sdcc ")
}

/// A call through a pointer can reach the functions with its signature whose address the program takes. A function from
/// an assembler has no signature here, so it can be the target of each call. The first function of a task is never the
/// target: its address is taken to start the task, and it does not return. The same goes for `labels`: they are places
/// within a function.
///
/// A pointer to a function with another signature, or one made from a number at run time, goes unnoticed.
pub fn read(elf: &Elf, labels: &BTreeSet<u16>) -> Result<Records, String> {
    let mut records = Records::default();
    // Functions without code share the address of the next one.
    let mut functions = HashMap::<u16, Vec<&str>>::new();
    let mut calls = Vec::new();
    let mut rest = &elf.calls[..];
    while !rest.is_empty() {
        let (address, text, next) = split_record(rest).ok_or("the section .mcs51.calls is damaged")?;
        rest = next;
        if address == 0 {
            // The linker writes this for a function that it left out. CODE never has a function there: the startup code
            // or the jump to it comes first.
            continue;
        }
        let unknown = || format!("the record \"{text}\" in .mcs51.calls has no meaning");
        let (kind, value) = text.split_once(' ').ok_or_else(unknown)?;
        match kind {
            "function" => functions.entry(address).or_default().push(value),
            "call" => calls.push((address, value)),
            "task" if is_name(value) => {
                if records.tasks.insert(value.into(), address).is_some_and(|other| other != address) {
                    return Err(format!("the program has two tasks with the name {value}"));
                }
            }
            "interrupt" if is_name(value) => _ = records.interrupts.insert((value.into(), address)),
            "switch" => {
                let bytes = value.parse::<u8>().ok().filter(|bytes| *bytes >= 2).ok_or_else(unknown)?;
                let most = records.switches.entry(address).or_default();
                *most = bytes.max(*most);
            }
            "locals" => {
                let (bytes, why) = value.split_once(' ').ok_or_else(unknown)?;
                records.locals.insert((address, bytes.parse().map_err(|_| unknown())?, why.into()));
            }
            _ => return Err(unknown()),
        }
    }

    let tasks = records.tasks.values().collect::<BTreeSet<_>>();
    let targets = elf.address_taken.iter().filter(|function| !tasks.contains(function) && !labels.contains(function));
    let fitting = |is_right: &dyn Fn(&str) -> bool| {
        let fits = |function: &&u16| functions.get(function).is_none_or(|known| known.iter().any(|s| is_right(s)));
        targets.clone().filter(fits).copied().collect::<BTreeSet<_>>()
    };
    for (address, signature) in calls {
        records.pointers.entry(address).or_default().extend(fitting(&|known| known == signature));
    }
    records.unlisted = fitting(&is_plain);
    Ok(records)
}

/// The address and the text of the first record, and what follows it.
fn split_record(records: &[u8]) -> Option<(u16, &str, &[u8])> {
    let (address, record) = records.split_first_chunk()?;
    let (text, next) = record.split_at(record.iter().position(|byte| *byte == 0)?);
    Some((u16::from_le_bytes(*address), str::from_utf8(text).ok()?, &next[1..]))
}

/// Whether a context can have this name. It becomes a part of symbols.
fn is_name(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(address: u16, text: &str) -> Vec<u8> {
        [&address.to_le_bytes(), text.as_bytes(), &[0]].concat()
    }

    fn error(calls: &[u8]) -> String {
        read(&Elf { calls: calls.to_vec(), ..Elf::default() }, &BTreeSet::new()).unwrap_err()
    }

    #[test]
    fn a_call_reaches_the_functions_with_its_signature_and_those_without_any() {
        let calls = [
            record(0x100, "function void(i8)"),
            record(0x200, "function void(i16)"),
            record(0x300, "function void(i8)"),
            record(0x309, "call void(i8)"),
            record(0x409, "call void(i16)"),
            record(0x409, "call void()"),
            record(0x509, "call i8()"),
        ];
        let pointers = |taken: &[u16]| {
            let elf = Elf { calls: calls.concat(), address_taken: taken.to_vec(), ..Elf::default() };
            read(&elf, &BTreeSet::new()).unwrap().pointers
        };
        let expected = |targets: [&[u16]; 3]| {
            let each = [0x309, 0x409, 0x509].into_iter().zip(targets);
            each.map(|(call, targets)| (call, targets.iter().copied().collect())).collect::<Pointers>()
        };
        assert_eq!(pointers(&[0x100, 0x200]), expected([&[0x100], &[0x200], &[]]));
        assert_eq!(pointers(&[0x200, 0x600]), expected([&[0x600], &[0x200, 0x600], &[0x600]]));
    }

    #[test]
    fn tasks_interrupts_and_switches() {
        let calls = [
            record(0x100, "task send_2"),
            record(0x200, "task blink"),
            record(0x200, "task blink"),
            record(0x300, "interrupt on_rx"),
            record(0x400, "switch 2"),
            record(0x500, "switch 7"),
            record(0x400, "switch 5"),
        ];
        let expected = Records {
            pointers: Pointers::new(),
            tasks: BTreeMap::from([("blink".into(), 0x200), ("send_2".into(), 0x100)]),
            interrupts: BTreeSet::from([("on_rx".into(), 0x300)]),
            switches: HashMap::from([(0x400, 5), (0x500, 7)]),
            ..Records::default()
        };
        assert_eq!(read(&Elf { calls: calls.concat(), ..Elf::default() }, &BTreeSet::new()), Ok(expected));
    }

    #[test]
    fn locals_on_the_stack() {
        let calls = [
            record(0x200, "locals 12 it can call itself"),
            record(0x100, "locals 300 interrupt 1 and main both reach it"),
            record(0x200, "locals 12 it can call itself"),
        ];
        let expected =
            [(0x100, 300, "interrupt 1 and main both reach it".into()), (0x200, 12, "it can call itself".into())];
        let records = read(&Elf { calls: calls.concat(), ..Elf::default() }, &BTreeSet::new());
        assert_eq!(records.map(|records| records.locals), Ok(BTreeSet::from(expected)));
    }

    #[test]
    fn a_function_that_the_linker_left_out_has_no_record() {
        let calls = [
            record(0, "switch 3"),
            record(0, "task gone"),
            record(0, "interrupt gone"),
            record(0, "locals 4 it can call itself"),
        ];
        assert_eq!(read(&Elf { calls: calls.concat(), ..Elf::default() }, &BTreeSet::new()), Ok(Records::default()));
    }

    #[test]
    fn a_call_through_a_pointer_does_not_reach_the_start_of_a_task() {
        let calls = [
            record(0x100, "function void()"),
            record(0x200, "function void()"),
            record(0x209, "call void()"),
            record(0x100, "task blink"),
        ];
        let elf = Elf { calls: calls.concat(), address_taken: vec![0x100, 0x200], ..Elf::default() };
        assert_eq!(read(&elf, &BTreeSet::new()).unwrap().pointers, Pointers::from([(0x209, BTreeSet::from([0x200]))]));
    }

    #[test]
    fn a_call_without_a_record_reaches_the_functions_that_c_can_call() {
        let calls = [
            record(0x100, "function void()"),
            record(0x200, "function void(i8)"),
            record(0x300, "function void()"),
            record(0x300, "task blink"),
            record(0x600, "function sdcc i16(i8)"),
        ];
        let taken = vec![0x100, 0x200, 0x300, 0x400, 0x500, 0x600];
        let elf = Elf { calls: calls.concat(), address_taken: taken, ..Elf::default() };
        let unlisted = |labels: &[u16]| read(&elf, &labels.iter().copied().collect()).unwrap().unlisted;
        assert_eq!(unlisted(&[]), BTreeSet::from([0x100, 0x400, 0x500, 0x600]));
        assert_eq!(unlisted(&[0x400, 0x700]), BTreeSet::from([0x100, 0x500, 0x600]));
    }

    #[test]
    fn a_damaged_section_says_nothing() {
        for calls in [&b"\x00"[..], b"\x00\x01call i8()"] {
            assert_eq!(error(calls), "the section .mcs51.calls is damaged");
        }
    }

    #[test]
    fn a_record_without_a_meaning_is_an_error() {
        for text in [
            "jump i8()",
            "task",
            "task ",
            "task a-b",
            "interrupt a.b",
            "switch",
            "switch 1",
            "switch 256",
            "locals 4",
            "locals many it can call itself",
        ] {
            assert_eq!(error(&record(0x100, text)), format!("the record \"{text}\" in .mcs51.calls has no meaning"));
        }
        let two = [record(0x100, "task blink"), record(0x200, "task blink")].concat();
        assert_eq!(error(&two), "the program has two tasks with the name blink");
    }
}
