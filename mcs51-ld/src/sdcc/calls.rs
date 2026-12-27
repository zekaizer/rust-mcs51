//! How the machine code of a C object calls functions of other objects. The file does not say how they are declared.

use std::collections::{BTreeSet, HashSet};

use crate::stack::length;

const SP: u8 = 0x81;

/// What an instruction does to the stack.
enum Step {
    Push,
    Pop,
    /// Takes this many bytes from it.
    Drop(u32),
    /// Adds bytes without a value.
    Reserve,
    /// Goes elsewhere, and perhaps comes back.
    Leave,
    None,
}

/// The instructions in `code`: the place, the opcode, and the two bytes behind it.
fn instructions(code: &[u8]) -> impl Iterator<Item = (u32, u8, [u8; 2])> {
    let mut next = 0;
    std::iter::from_fn(move || {
        let at = next as usize;
        let byte = |n: usize| code.get(at + n).copied();
        let opcode = byte(0)?;
        next += u32::from(length(opcode));
        Some((at as u32, opcode, [1, 2].map(|n| byte(n).unwrap_or(0))))
    })
}

/// The calls in `code` that have arguments on the stack, by the place of the address in the instruction. These bytes are
/// from `push`, and the caller drops them when it has the result. `is_variable` says whether the byte at a place is the
/// address of a variable in the source.
pub fn with_arguments_on_the_stack(code: &[u8], is_variable: impl Fn(u32) -> bool) -> BTreeSet<u32> {
    // Only jumps within a function are relative.
    let targets = instructions(code).filter_map(|(at, opcode, operands)| {
        let distance = match opcode {
            0x40 | 0x50 | 0x60 | 0x70 | 0x80 | 0xd8..=0xdf => operands[0],
            0x10 | 0x20 | 0x30 | 0xb4..=0xbf | 0xd5 => operands[1],
            _ => return None,
        };
        (at + u32::from(length(opcode))).checked_add_signed(i32::from(distance as i8))
    });
    let targets = targets.collect::<HashSet<_>>();

    let mut calls = BTreeSet::new();
    // How many bytes on top of the stack are from `push`.
    let mut pushed = 0u32;
    // A function begins with `push` of registers. It saves them, or gives its first parameter a place on the stack.
    let mut is_start = true;
    // The last call that had such bytes, and how many have come on top since.
    let mut last = None;
    // The number in `add a,#n`.
    let mut sum = 0;
    for (at, opcode, operands) in instructions(code) {
        let step = match (opcode, operands) {
            (0xc0, _) => Step::Push,
            (0xd0, _) => Step::Pop,
            (0x15, [SP, _]) => Step::Drop(1),
            // `mov sp,a`: the sum of the stack pointer and a negative number.
            (0xf5, [SP, _]) if sum >= 0x80 => Step::Drop(0x100 - sum),
            // `mov sp,_bp` at the end of a function.
            (0x85, [_, SP]) => Step::Drop(pushed),
            (0x05 | 0xf5 | 0x75, [SP, _]) => Step::Reserve,
            (0x02 | 0x12 | 0x22 | 0x32 | 0x73 | 0x80, _) => Step::Leave,
            (0x10 | 0x20 | 0x30 | 0x40 | 0x50 | 0x60 | 0x70 | 0xb4..=0xbf | 0xd5 | 0xd8..=0xdf, _) => Step::Leave,
            _ if opcode & 0x0f == 0x01 => Step::Leave,
            _ => Step::None,
        };

        last = match (last, &step) {
            (Some((call, above)), Step::Push) => Some((call, above + 1)),
            (Some((call, above @ 1..)), Step::Pop) => Some((call, above - 1)),
            (Some((call, 0)), Step::Drop(_)) => {
                calls.insert(call);
                None
            }
            (last, Step::None) => last,
            _ => None,
        };
        if pushed > 0 && opcode & 0x1f == 0x11 {
            last = Some((at, 0));
        } else if pushed > 0 && opcode == 0x12 {
            last = Some((at + 1, 0));
        }

        // `mov _bp,sp` comes after the registers that a function saves.
        let is_end = matches!(opcode, 0x02 | 0x22 | 0x32 | 0x73 | 0x80) || opcode & 0x1f == 0x01;
        let next = at + u32::from(length(opcode));
        let begins = is_end && !targets.contains(&next) || matches!((opcode, operands), (0x85, [SP, _]));
        let is_register = matches!(step, Step::Push) && !is_variable(at + 1);
        pushed = match step {
            _ if begins => 0,
            Step::Push if is_start && is_register => pushed,
            Step::Push => pushed + 1,
            Step::Pop => pushed.saturating_sub(1),
            Step::Drop(bytes) => pushed.saturating_sub(bytes),
            Step::Reserve => 0,
            // `ret` in the middle of a function goes to an address from `push`.
            Step::Leave if opcode == 0x22 => pushed.saturating_sub(2),
            Step::Leave | Step::None => pushed,
        };
        is_start = begins || is_start && is_register;
        sum = if opcode == 0x24 { u32::from(operands[0]) } else { 0 };
    }
    calls
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `code` in hexadecimal, with `??` for each byte that the linker sets.
    fn calls(code: &str) -> Vec<u32> {
        let bytes = code.split(' ').map(|byte| u8::from_str_radix(byte, 16)).collect::<Vec<_>>();
        let code = bytes.iter().map(|byte| byte.clone().unwrap_or(0)).collect::<Vec<_>>();
        with_arguments_on_the_stack(&code, |at| bytes[at as usize].is_err()).into_iter().collect()
    }

    #[test]
    fn the_caller_drops_what_it_has_pushed() {
        for (code, expected) in [
            ("E4 C0 E0 12 ?? ?? 15 81 22", &[4][..]),
            ("E4 C0 E0 11 ?? 15 81 22", &[3]),
            // It moves the result first.
            ("E4 C0 E0 12 ?? ?? AF 82 15 81 22", &[4]),
            ("E4 C0 E0 12 ?? ?? C0 00 A8 ?? A6 82 D0 00 15 81 22", &[4]),
            // Several bytes at once. With locals on the stack only the end of the function may do it.
            ("E4 C0 E0 C0 E0 C0 E0 C0 E0 12 ?? ?? E5 81 24 FC F5 81 22", &[10]),
            ("E4 C0 E0 C0 E0 C0 E0 C0 E0 12 ?? ?? E5 81 24 FC 85 ?? 81 D0 ?? 22", &[10]),
            // The first instruction pushes an argument.
            ("22 C0 ?? 75 82 08 12 ?? ?? 15 81 22", &[7]),
            // Behind a branch around a jump, which is not the start of a function.
            ("22 60 03 02 ?? ?? C0 07 12 ?? ?? 15 81 22", &[9]),
            // The result of the first call is an argument of the second.
            ("E4 C0 E0 12 ?? ?? C0 82 12 ?? ?? 15 81 15 81 22", &[9]),
            // The arguments of the first call are gone when the second one begins.
            ("05 81 E4 C0 E0 12 ?? ?? 15 81 12 ?? ?? 15 81 22", &[6]),
        ] {
            assert_eq!(calls(code), expected, "{code}");
        }
    }

    #[test]
    fn other_bytes_on_the_stack_are_no_arguments() {
        for code in [
            "12 ?? ?? 22",
            "E4 C0 E0 12 ?? ?? D0 E0 22",
            // Locals of the function: one that gets a value, one without, and many. With `_bp`, and without.
            "C0 ?? 85 81 ?? C0 82 12 ?? ?? 15 81 D0 ?? 22",
            "C0 ?? 85 81 ?? 05 81 12 ?? ?? 15 81 D0 ?? 22",
            "C0 ?? E5 81 F5 ?? 24 09 F5 81 12 ?? ?? 85 ?? 81 D0 ?? 22",
            "22 C0 82 12 ?? ?? 15 81 22",
            "02 ?? ?? C0 82 12 ?? ?? 15 81 22",
            "80 FE C0 82 12 ?? ?? 15 81 22",
            // Behind a call through a pointer, which pushes the address and goes there with `ret`.
            "05 81 E4 C0 E0 12 ?? ?? 80 08 C0 ?? C0 ?? 75 82 01 22 15 81 12 ?? ?? 15 81 22",
            "E5 81 24 09 F5 81 12 ?? ?? E5 81 24 F7 F5 81 22",
        ] {
            assert!(calls(code).is_empty(), "{code}");
        }
    }
}
