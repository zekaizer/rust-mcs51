// A result of two bytes, the first computed and the second a constant. The constant needs A on its way to a virtual
// register, where the first one stayed in A: `ran out of registers during register allocation`.
// The functions are called through pointers in RAM, or the callers would know the constant and the result go away.
// Expected for each pair (x, y) of the input: x ^ y and 0, x * 232 and 0.
// RUN: => f5 00 80 00 a6 00 20 00 9c 00 58 00 2e 00 c0 00 ff 00 18 00 00 00 18 00 80 00 00 00 01 00 e8 00
#![no_std]
#![no_main]
use io::*;

type Function = fn(u8, u8) -> (u8, bool);

fn differ(x: u8, y: u8) -> (u8, bool) {
    (x ^ y, false)
}

fn scale(x: u8, _: u8) -> (u8, bool) {
    (x.wrapping_mul(232), false)
}

static mut FUNCTION: Function = differ;

fn call(f: Function, x: u8, y: u8) {
    // SAFETY: a case has one thread, and no reference to FUNCTION exists.
    let (a, b) = unsafe {
        (&raw mut FUNCTION).write_volatile(f);
        (&raw const FUNCTION).read_volatile()(x, y)
    };
    put(a);
    put(b as u8);
}

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    for i in 0..4 {
        let (x, y) = (inp(2 * i), inp(2 * i + 1));
        call(differ, x, y);
        call(scale, x, y);
    }
}
