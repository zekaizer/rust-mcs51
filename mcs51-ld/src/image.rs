//! The contents of CODE as Intel HEX and as a raw binary.

use std::fmt::Write;

use crate::elf::Chunk;

/// Intel HEX with 16-bit addresses.
pub fn hex(code: &[Chunk]) -> String {
    let mut out = String::new();
    for chunk in code {
        for (i, bytes) in chunk.bytes.chunks(16).enumerate() {
            record(&mut out, chunk.address + 16 * i as u32, 0, bytes);
        }
    }
    record(&mut out, 0, 1, &[]);
    out
}

fn record(out: &mut String, address: u32, kind: u8, bytes: &[u8]) {
    let [high, low] = u16::try_from(address).expect("the linker keeps CODE below 0x10000").to_be_bytes();
    let mut sum = 0u8;
    out.push(':');
    for byte in [bytes.len() as u8, high, low, kind].iter().chain(bytes) {
        sum = sum.wrapping_add(*byte);
        write!(out, "{byte:02X}").unwrap();
    }
    writeln!(out, "{:02X}", sum.wrapping_neg()).unwrap();
}

/// Every byte from address `start` to the last one in use. Gaps have the value of erased flash, 0xff.
pub fn binary(code: &[Chunk], start: u32) -> Vec<u8> {
    let mut out = Vec::new();
    for chunk in code {
        out.resize((chunk.address - start) as usize, 0xff);
        out.extend(&chunk.bytes);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_records_have_at_most_16_bytes_and_a_checksum() {
        let code = [
            Chunk { address: 0x0100, bytes: vec![0x21, 0x46, 0x01, 0x36] },
            Chunk { address: 0xfff0, bytes: (0..15).collect() },
            Chunk { address: 0x1000, bytes: vec![0; 17] },
        ];
        let expected = "\
:04010000214601365D
:0FFFF000000102030405060708090A0B0C0D0E99
:1010000000000000000000000000000000000000E0
:0110100000DF
:00000001FF
";
        assert_eq!(hex(&code), expected);
    }

    #[test]
    fn a_binary_starts_at_the_start_of_code_and_fills_gaps() {
        let code = [Chunk { address: 0x4001, bytes: vec![1, 2] }, Chunk { address: 0x4005, bytes: vec![3] }];
        assert_eq!(binary(&code, 0x4000), [0xff, 1, 2, 0xff, 0xff, 3]);
    }
}
