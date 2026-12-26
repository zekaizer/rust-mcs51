// RUN: => 71 1f 99 db 6a 61 75 7b 6e c2 95 01 00 03 02 00 80 ff ff 80 7f f4 01 40 9c ff 00 00 ff 02 01 0b 34 33 93 e0 06 f6 78 92 34 71 1f 99 db 6a 61 75 7b 6e c2 ee 01 00 03 02 00 80 ff ff 80 7f f4 01 40 9c ff 00 00 ff 09 01 03 ff fe 00 7e 01 00 02 ff ff
//! Slices, arrays of structures and constant tables behind an index, with the checks of the bounds that rustc adds. The
//! expected bytes come from the same source built for the host.
#![no_std]
#![no_main]
use io::*;

#[derive(Clone, Copy, Default)]
struct Entry {
    kind: u8,
    value: u16,
    flags: [u8; 2],
}

const fn table() -> [u8; 256] {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 256 {
        t[i] = (i as u8).wrapping_mul(29).rotate_left(3) ^ 0x71;
        i += 1;
    }
    t
}
static TABLE: [u8; 256] = table();
static WORDS: [u16; 9] = [1, 0x203, 0x8000, 0xffff, 0x7f80, 500, 40000, 0x00ff, 0xff00];

#[inline(never)]
fn look_up(i: u8) -> u8 {
    TABLE[i as usize]
}
#[inline(never)]
fn look_up_twice(i: u8) -> u8 {
    TABLE[TABLE[i as usize] as usize]
}
#[inline(never)]
fn crc(data: &[u8]) -> u8 {
    data.iter().fold(0xff, |c, &b| TABLE[(c ^ b) as usize])
}
#[inline(never)]
fn word(i: u8) -> u16 {
    WORDS[i as usize]
}
#[inline(never)]
fn get(s: &[u8], i: u8) -> Option<&u8> {
    s.get(i as usize)
}
#[inline(never)]
fn exchange(s: &mut [u8], i: u8, j: u8) {
    s.swap(i as usize, j as usize);
}
#[inline(never)]
fn add_to(s: &mut [u16], i: u8, v: u16) {
    s[i as usize] = s[i as usize].wrapping_add(v);
}
#[inline(never)]
fn masked(s: &[u8; 16], i: u16) -> u8 {
    s[(i & 15) as usize]
}
#[inline(never)]
fn set(e: &mut [Entry; 6], i: u8, v: u16) {
    let e = &mut e[i as usize];
    e.kind = v as u8;
    e.value = v;
    e.flags[(v & 1) as usize] ^= 0x80;
}
#[inline(never)]
fn total(e: &[Entry; 6], i: u8) -> u16 {
    let e = &e[i as usize];
    e.value + e.kind as u16 + e.flags[1] as u16
}
#[inline(never)]
fn matrix(m: &[[u8; 5]; 4], i: u8, j: u8) -> u8 {
    m[i as usize][j as usize]
}

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    let input: [u8; 16] = arr();
    let mut a = input;
    for i in [0, 1, 127, 128, 255] {
        put(look_up(i));
        put(look_up_twice(i));
    }
    put(crc(&input));
    for i in 0..9 {
        put16(word(i));
    }
    put(get(&a, 15).copied().unwrap_or(1));
    put(get(&a, 16).copied().unwrap_or(1));
    exchange(&mut a, 2, 13);
    put(a[2]);
    put(masked(&a, 0x7ffd));
    let mut w = [in16(0), in16(2), in16(4)];
    add_to(&mut w, 1, 0x00ff);
    put16(w[1]);
    let mut e = [Entry::default(); 6];
    for i in 0..6 {
        set(&mut e, i, in16(i));
    }
    for i in [0, 5] {
        put16(total(&e, i) & 0x7fff);
    }
    let m = core::array::from_fn(|i| core::array::from_fn(|j| input[(i * 5 + j) % 16]));
    put(matrix(&m, 3, 4));
    put(matrix(&m, 0, 2));
}
