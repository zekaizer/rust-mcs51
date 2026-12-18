#![no_std]
//! Test cases shared by the host oracle and the 8051 build.

/// XDATA fixture addresses shared by the firmware images and their tests.
pub mod map {
    /// Images write their results here.
    pub const MAILBOX: u16 = 0x7C00;
    /// Tests write inputs here before the run.
    pub const INBUF: u16 = 0x7D00;
}

/// One case per image: f32 and f64 soft-float together exceed 64 KB of CODE.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Case {
    U128,
    Recursion,
    F32,
    F64,
}

impl Case {
    pub const ALL: [Case; 4] = [Case::U128, Case::Recursion, Case::F32, Case::F64];

    /// Name of the firmware bin that runs this case.
    pub fn bin(self) -> &'static str {
        match self {
            Case::U128 => "xt_u128",
            Case::Recursion => "xt_recursion",
            Case::F32 => "xt_f32",
            Case::F64 => "xt_f64",
        }
    }
}

fn u16_at(i: &[u8; 16], k: usize) -> u16 { u16::from_le_bytes([i[k], i[k + 1]]) }
fn u32_at(i: &[u8; 16], k: usize) -> u32 { u32::from_le_bytes([i[k], i[k + 1], i[k + 2], i[k + 3]]) }
fn u64_at(i: &[u8; 16], k: usize) -> u64 { (u32_at(i, k) as u64) | ((u32_at(i, (k + 4) % 12) as u64) << 32) }
fn u128_all(i: &[u8; 16]) -> u128 { u128::from_le_bytes(*i) }

struct Out<'a> { b: &'a mut [u8; 64], n: usize }
impl Out<'_> {
    fn put(&mut self, bytes: &[u8]) { for &x in bytes { self.b[self.n] = x; self.n += 1; } }
}

#[inline(never)]
fn case_u128(i: &[u8; 16], o: &mut Out) {
    let a = u128_all(i);
    let b = (u64_at(i, 3) as u128) | 1;
    o.put(&a.wrapping_mul(b).to_le_bytes()[..8]);
    o.put(&(a / b).to_le_bytes()[..8]);
    o.put(&(a % b).to_le_bytes()[..4]);
    let s = (a as i128) >> (i[0] & 127);
    o.put(&s.to_le_bytes()[12..16]);
    o.put(&[(a > b) as u8, ((a as i128) < (b as i128)) as u8, a.leading_zeros() as u8, a.count_ones() as u8]);
}

#[inline(never)]
fn fib(n: u8) -> u16 { if n < 2 { n as u16 } else { fib(n - 1).wrapping_add(fib(n - 2)) } }
#[inline(never)]
fn is_even(n: u8) -> u16 { if n == 0 { 1 } else { is_odd(n - 1).wrapping_add(n as u16) } }
#[inline(never)]
fn is_odd(n: u8) -> u16 { if n == 0 { 0 } else { is_even(n - 1).wrapping_mul(3) } }
/// Recursion with a local array that must survive the nested call.
#[inline(never)]
fn deep(n: u8, seed: u16) -> u16 {
    let mut buf = [0u16; 4];
    for k in 0..4 { buf[k] = seed.wrapping_mul(k as u16 + 1) ^ n as u16; }
    let inner = if n == 0 { 0 } else { deep(n - 1, seed.rotate_left(3)) };
    buf.iter().fold(inner, |a, &x| a.wrapping_mul(31).wrapping_add(x))
}

#[inline(never)]
fn case_recursion(i: &[u8; 16], o: &mut Out) {
    o.put(&fib(i[0] % 15).to_le_bytes());
    o.put(&is_even(i[1] % 20).to_le_bytes());
    o.put(&deep(i[2] % 6, u16_at(i, 3)).to_le_bytes());
}

#[inline(never)]
fn case_f32(i: &[u8; 16], o: &mut Out) {
    let a = (u16_at(i, 0) as i16) as f32 / 7.0;
    let b = (u32_at(i, 2) % 100_000) as f32 * 0.125 + 0.5;
    o.put(&(a + b).to_bits().to_le_bytes());
    o.put(&(a * b - 3.25).to_bits().to_le_bytes());
    o.put(&(b / (a.abs() + 1.0)).to_bits().to_le_bytes());
    o.put(&((a * 1000.0) as i32).to_le_bytes());
    o.put(&[(a < b) as u8, (a == a) as u8, (b >= 1e4) as u8, (a as u8)]);
}

#[inline(never)]
fn case_f64(i: &[u8; 16], o: &mut Out) {
    let a = (u32_at(i, 0) as i32) as f64 / 3.0;
    let b = u64_at(i, 4) as f64 * 1.0e-6 + 2.0;
    o.put(&(a + b).to_bits().to_le_bytes());
    o.put(&(a * b).to_bits().to_le_bytes());
    o.put(&(a / b).to_bits().to_le_bytes());
    o.put(&((b as f32) as f64 - b).to_bits().to_le_bytes());
    o.put(&(a as i64).to_le_bytes());
    o.put(&[(a > b) as u8, (a <= b) as u8, ((a - b) as u32 > 7) as u8, 0]);
}

/// Writes the output of `case` on `inp` to `out` and returns its length.
pub fn run_case(case: Case, inp: &[u8; 16], out: &mut [u8; 64]) -> usize {
    let mut o = Out { b: out, n: 0 };
    match case {
        Case::U128 => case_u128(inp, &mut o),
        Case::Recursion => case_recursion(inp, &mut o),
        Case::F32 => case_f32(inp, &mut o),
        Case::F64 => case_f64(inp, &mut o),
    }
    o.n
}
