// RUN(xdata): => 09 34 ed 13 1f 2f 61 eb e0 46 20 7d f0 09 00 00 c3 2d 00 00 00 00 00 00 00 00 00 00 00 00 00 00 81 14 88 af d0 38 cd ad 09 57 9f f8 fe 09 00 00 7e ac 00 00 00 00 00 00 00 00 00 00 00 00 00 00
// XFAIL(idata): => 09 34 ed 13 1f 2f 61 eb e0 46 20 7d f0 09 00 00 c3 2d 00 00 00 00 00 00 00 00 00 00 00 00 00 00 81 14 88 af d0 38 cd ad 09 57 9f f8 fe 09 00 00 7e ac 00 00 00 00 00 00 00 00 00 00 00 00 00 00
//! The frames of this chain of calls take more than internal RAM has. Each one alone would fit, so the compiler does not
//! refuse it, and the program stops at the end of the stack.
#![no_std]
#![no_main]
use io::*;
#[inline(never)]
fn both(a: i128, b: i128) -> (i128, i128) {
    (a / b, a % b)
}
#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    let a = i128::from_le_bytes(core::array::from_fn(|i| inp(i as u8)));
    let b = in16(1) as i128 | 1;
    let (q, r) = both(a, b);
    q.to_le_bytes().into_iter().chain(r.to_le_bytes()).for_each(put);
}
