// Quotients and remainders of words and longs: by constants, for which up to 15 there is a routine of its own, and by
// variables; both results of one division, and only one of them. Each four bytes are the checksum of one kind.
// RUN: => 2f d5 8a 29 c2 86 f2 90 64 17 d3 5c 17 90 a4 36 cd 82 10 bf cb d8 24 91 fb 7c 76 c8 42 54 f0 6f ec ef 4a 3c d2 05 15 f8 e3 a8 5c 23 df 7b 3b 76 b7 c9 d3 d5 74 1e cc 44 98 61 9a 64 09 3c ba 5e 18 f0 45 55 af 02 4c d1
// RUN(xdata): -Copt-level=2 => 2f d5 8a 29 c2 86 f2 90 64 17 d3 5c 17 90 a4 36 cd 82 10 bf cb d8 24 91 fb 7c 76 c8 42 54 f0 6f ec ef 4a 3c d2 05 15 f8 e3 a8 5c 23 df 7b 3b 76 b7 c9 d3 d5 74 1e cc 44 98 61 9a 64 09 3c ba 5e 18 f0 45 55 af 02 4c d1
// RUN(xdata): -Copt-level=0 => 2f d5 8a 29 c2 86 f2 90 64 17 d3 5c 17 90 a4 36 cd 82 10 bf cb d8 24 91 fb 7c 76 c8 42 54 f0 6f ec ef 4a 3c d2 05 15 f8 e3 a8 5c 23 df 7b 3b 76 b7 c9 d3 d5 74 1e cc 44 98 61 9a 64 09 3c ba 5e 18 f0 45 55 af 02 4c d1
#![no_std]
#![no_main]
use io::*;

struct Random(u32);
impl Random {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        let shift = self.0 >> 27;
        match self.0 >> 24 & 7 {
            0 => !0 << shift,
            1 => !0 >> shift,
            _ => self.0 >> shift,
        }
    }
}

#[inline(never)]
fn both<const D: u32>(n: u32) -> (u32, u32) {
    (n / D, n % D)
}
#[inline(never)]
fn both_words<const D: u16>(n: u16) -> (u16, u16) {
    (n / D, n % D)
}
#[inline(never)]
fn quotient<const D: u32>(n: u32) -> u32 {
    n / D
}
#[inline(never)]
fn remainder<const D: u32>(n: u32) -> u32 {
    n % D
}
#[inline(never)]
fn quotient_word<const D: u16>(n: u16) -> u16 {
    n / D
}
#[inline(never)]
fn remainder_word<const D: u16>(n: u16) -> u16 {
    n % D
}
// The remainder is only of use behind a branch.
#[inline(never)]
fn sometimes(n: u32, d: u32) -> u32 {
    let q = n / d;
    if q & 1 == 0 { q } else { n % d }
}
#[inline(never)]
fn variable(n: u32, d: u32) -> (u32, u32) {
    (n % d, n / d)
}
#[inline(never)]
fn variable_words(n: u16, d: u16) -> (u16, u16) {
    (n % d, n / d)
}
#[inline(never)]
fn digits(mut n: u32) -> u32 {
    let mut all = 0;
    loop {
        all = all << 4 | n % 10;
        n /= 10;
        if n == 0 {
            return all;
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    let mut random = Random((in16(0) as u32 | (in16(2) as u32) << 16) | 1);
    let mut sums = [0u32; 9];
    for _ in 0..40u8 {
        let mut sums = sums.iter_mut();
        let mut add = |v: u32| {
            let sum = sums.next().unwrap();
            *sum = sum.rotate_left(5).wrapping_add(v);
        };
        let pair = |(q, r): (u32, u32)| q.rotate_left(16) ^ r;
        let words = |(q, r): (u16, u16)| (q as u32) << 16 ^ r as u32;
        let (n, d) = (random.next(), random.next().max(1));
        let (word, by) = (n as u16, (d as u16).max(1));
        add(pair(both::<10>(n)) ^ pair(both::<15>(n)) ^ pair(both::<3>(n)));
        add(words(both_words::<10>(word)) ^ words(both_words::<7>(word)) ^ words(both_words::<13>(word)));
        add(quotient::<6>(n) ^ quotient::<100>(n) ^ quotient::<16>(n));
        add(remainder::<14>(n) ^ remainder::<1000>(n) ^ remainder::<8>(n));
        add((quotient_word::<9>(word) ^ remainder_word::<11>(word) ^ quotient_word::<60>(word)) as u32);
        add(sometimes(n, d));
        add(pair(variable(n, d)));
        add(words(variable_words(word, by)));
        add(digits(n));
    }
    for sum in sums {
        put16(sum as u16);
        put16((sum >> 16) as u16);
    }
}
