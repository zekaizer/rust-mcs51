// RUN: => 06 20 1b d5 35 4a d2 2e 64 e4 06 d5 35 4a d2 2e 64 e4 2f 27 19 86 f9 d0 28 1d 8d 85 60 a8 a8 5d dd a2 5e 22 dd 5c 5f 5d dd 5d 5e 22 dd 5c 5f 5d dd 82 5d de 5d 22 aa 58 20 02 dd 5f a3 22
// Small arrays by value. rustc passes them as one integer of 1 to 8 bytes, 3 bytes among them, or behind a pointer.
#![no_std]
#![no_main]
include!("../../support/abi.rs");

macro_rules! aggregate {
    ($abi:literal, $n:literal) => {{
        #[inline(never)]
        extern $abi fn make(at: u8) -> [u8; $n] {
            core::array::from_fn(|k| get(at + k as u8))
        }
        #[inline(never)]
        extern $abi fn mix(a: u8, v: [u8; $n], b: u16, w: [u8; $n]) -> [u8; $n] {
            touch(a);
            core::array::from_fn(|k| v[k].wrapping_add(w[$n - 1 - k]) ^ a ^ b as u8)
        }
        let v = make(0);
        let w = make(8);
        for b in hide(mix as extern $abi fn(u8, [u8; $n], u16, [u8; $n]) -> [u8; $n])(0x11, v, 0x2233, w) {
            put(b)
        }
    }};
}

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    get_input();
    aggregate!("Rust", 1);
    aggregate!("Rust", 2);
    aggregate!("Rust", 3);
    aggregate!("Rust", 4);
    aggregate!("C", 1);
    aggregate!("C", 3);
    aggregate!("C", 4);
    aggregate!("C", 5);
    aggregate!("C", 8);
}
