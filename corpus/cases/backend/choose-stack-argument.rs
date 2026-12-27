// A choice of two arguments that are both on the stack: `Cannot select: i16 = FrameIndex`.
// The function is called through a pointer in RAM, or the arguments that it does not read would go away.
// Expected for each pair (x, y) of the input: x if its highest bit is set, else y.
// RUN: => f0 92 a7 56 12 00 0b 02 80 ff 80 00 80 fd 03 fa
#![no_std]
#![no_main]
use io::*;

type Choose = fn(bool, u8, u8, u8, u8, u8, u8, u8, u8, u8) -> u8;

fn choose(c: bool, _: u8, _: u8, _: u8, _: u8, _: u8, _: u8, _: u8, x: u8, y: u8) -> u8 {
    if c { x } else { y }
}

static mut CHOOSE: Choose = choose;

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    // SAFETY: a case has one thread, and nothing writes the pointer.
    let choose = unsafe { (&raw const CHOOSE).read_volatile() };
    for i in 0..8 {
        let (x, y) = (inp(2 * i), inp(2 * i + 1));
        put(choose(x & 0x80 != 0, 1, 2, 3, 4, 5, 6, 7, x, y));
    }
}
