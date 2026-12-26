// RUN: => 4b 07
// The last byte of a constant is read through its end: an address of which LLVM makes the number -1 with the address as
// its index.
#![no_std]
#![no_main]
use io::{inp, put};

#[inline(never)]
fn last(seed: u8) -> u8 {
    b"OK".iter().skip_while(|&&x| x & 2 == 1).fold(seed, |_, &x| x)
}

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    put(last(inp(0)));
    put(7);
}
