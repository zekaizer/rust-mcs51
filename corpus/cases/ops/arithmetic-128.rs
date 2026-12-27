// Multiplication, division and shifts of 128-bit integers, which need 16 virtual registers.
// RUN: => a0 39 7a 39 07 02 fe 1c 02 00 00 00 00 00 00 00 3c 01 84 7c 0b de 7c 03 f6 21 00 00 00 00 00 00 00 00 bb 01
// RUN: -Copt-level=2 => a0 39 7a 39 07 02 fe 1c 02 00 00 00 00 00 00 00 3c 01 84 7c 0b de 7c 03 f6 21 00 00 00 00 00 00 00 00 bb 01
// RUN: -Copt-level=0 -Coverflow-checks=on => a0 39 7a 39 07 02 fe 1c 02 00 00 00 00 00 00 00 3c 01 84 7c 0b de 7c 03 f6 21 00 00 00 00 00 00 00 00 bb 01
#![no_std]
#![no_main]
use io::*;

fn long(v: u64) {
    for i in 0..4 {
        put16((v >> (16 * i)) as u16);
    }
}

#[inline(never)]
fn u128s(high: u64, low: u64) {
    let x = (high as u128) << 64 | low as u128;
    long((x / 0x1_0000_0001) as u64);
    long((x as i128 >> (low as u32 & 127)) as u64);
    put((x % 1_000_000_007) as u8);
    put(x.checked_mul(3).is_some() as u8);
}

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    let a = in16(0) as u64 | (in16(2) as u64) << 16 | (in16(4) as u64) << 32 | (in16(6) as u64) << 48;
    let b = in16(9) as u64 | (in16(11) as u64) << 16 | (in16(13) as u64) << 32 | (inp(15) as u64) << 48;
    u128s(b, a);
}
