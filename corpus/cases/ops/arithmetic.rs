// Arithmetic as Rust programs write it, on types wider than the machine. A debug build checks for overflows.
// RUN: => d9 43 ef 23 13 d1 2a 00 74 d7 00 00 00 00 00 00 b1 df 9c c3 e3 d1 fa e0 e0 59 c1 17 d0 48 9e ee 01 01 1f 00 01 00 00 00 00 00 00 00 00 a0 39 7a 39 07 02 fe 1c 02 00 00 00 00 00 00 00 3c 01 00 14 c6 44 00 ec b5 44 00 db bf 47 98 29 bc 41 00 80 06 42 00 40 81 42 32 e2 95 76 ff ff 40 00 01 00 00 00 90 6e 66 05 00 62 de bc 79 26 00 00 00 9e 02 02 00 00 00 00 00 26 31 74 0d df 3e c2 80 7f 80 ff ff 00 80 01 00 0f 07 1c 00 01 00 00 00 00 00 00 00 00 84 7c 0b de 7c 03 f6 21 00 00 00 00 00 00 00 00 bb 01 80 83 fc c6 40 c0 00 c7 9f 01 1f cb 4b 7c cc c2 00 00 9b c2 00 00 c8 c2 6b 2a c9 78 00 00 7f 01 01 00 00 00 00 2f 09 8c ff
// RUN: -Copt-level=2 => d9 43 ef 23 13 d1 2a 00 74 d7 00 00 00 00 00 00 b1 df 9c c3 e3 d1 fa e0 e0 59 c1 17 d0 48 9e ee 01 01 1f 00 01 00 00 00 00 00 00 00 00 a0 39 7a 39 07 02 fe 1c 02 00 00 00 00 00 00 00 3c 01 00 14 c6 44 00 ec b5 44 00 db bf 47 98 29 bc 41 00 80 06 42 00 40 81 42 32 e2 95 76 ff ff 40 00 01 00 00 00 90 6e 66 05 00 62 de bc 79 26 00 00 00 9e 02 02 00 00 00 00 00 26 31 74 0d df 3e c2 80 7f 80 ff ff 00 80 01 00 0f 07 1c 00 01 00 00 00 00 00 00 00 00 84 7c 0b de 7c 03 f6 21 00 00 00 00 00 00 00 00 bb 01 80 83 fc c6 40 c0 00 c7 9f 01 1f cb 4b 7c cc c2 00 00 9b c2 00 00 c8 c2 6b 2a c9 78 00 00 7f 01 01 00 00 00 00 2f 09 8c ff
// RUN: -Copt-level=0 -Coverflow-checks=on => d9 43 ef 23 13 d1 2a 00 74 d7 00 00 00 00 00 00 b1 df 9c c3 e3 d1 fa e0 e0 59 c1 17 d0 48 9e ee 01 01 1f 00 01 00 00 00 00 00 00 00 00 a0 39 7a 39 07 02 fe 1c 02 00 00 00 00 00 00 00 3c 01 00 14 c6 44 00 ec b5 44 00 db bf 47 98 29 bc 41 00 80 06 42 00 40 81 42 32 e2 95 76 ff ff 40 00 01 00 00 00 90 6e 66 05 00 62 de bc 79 26 00 00 00 9e 02 02 00 00 00 00 00 26 31 74 0d df 3e c2 80 7f 80 ff ff 00 80 01 00 0f 07 1c 00 01 00 00 00 00 00 00 00 00 84 7c 0b de 7c 03 f6 21 00 00 00 00 00 00 00 00 bb 01 80 83 fc c6 40 c0 00 c7 9f 01 1f cb 4b 7c cc c2 00 00 9b c2 00 00 c8 c2 6b 2a c9 78 00 00 7f 01 01 00 00 00 00 2f 09 8c ff
#![no_std]
#![no_main]
use io::*;

fn long(v: u64) {
    for i in 0..4 {
        put16((v >> (16 * i)) as u16);
    }
}

fn single(v: f32) {
    put16(v.to_bits() as u16);
    put16((v.to_bits() >> 16) as u16);
}

#[inline(never)]
fn u64s(a: u64, b: u64) {
    long(a / (b >> 40 | 1));
    long((a as i64 % (b >> 33 | 1) as i64) as u64);
    long(a.wrapping_mul(b).swap_bytes());
    long(a.rotate_left(b as u32 & 63));
    put(a.leading_zeros() as u8);
    put(b.trailing_zeros() as u8);
    put((a ^ b).count_ones() as u8);
    put(a.checked_mul(b).is_some() as u8);
    put((a >> 40).checked_mul(b >> 40).is_some() as u8);
    long((a as i64).saturating_mul(b as i64 >> 62) as u64);
}

#[inline(never)]
fn u128s(high: u64, low: u64) {
    let x = (high as u128) << 64 | low as u128;
    long((x / 0x1_0000_0001) as u64);
    long((x as i128 >> (low as u32 & 127)) as u64);
    put((x % 1_000_000_007) as u8);
    put(x.checked_mul(3).is_some() as u8);
}

#[inline(never)]
fn f32s(x: i16, y: i16) {
    let (a, b) = (x as f32, y as f32 / 8.0);
    single(a + b);
    single(a - b);
    single(a * b);
    single(a / b);
    single(a % b);
    single(a.min(b).max(-100.0));
    single(a.abs() * 1e30);
    put16((a * b) as u16);
    put(b as i8 as u8);
    put((a < b) as u8);
    put((a / 0.0 * 0.0).is_nan() as u8);
    long((a * 1e12) as i64 as u64);
}

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    let a = in16(0) as u64 | (in16(2) as u64) << 16 | (in16(4) as u64) << 32 | (in16(6) as u64) << 48;
    let b = in16(9) as u64 | (in16(11) as u64) << 16 | (in16(13) as u64) << 32 | (inp(15) as u64) << 48;
    u64s(a, b);
    u128s(b, a);
    f32s(in16(0) as i16, in16(14) as i16);
}
