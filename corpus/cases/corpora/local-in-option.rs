// RUN: => f1 f0 80 7f
#![no_std]
#![no_main]
use io::*;

/// `iter_mut` of an enum: the pointer is that of a local or null. The store went to XDATA while the local was in internal
/// RAM, without a message.
#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    let v = inp(0);
    let mut r: Result<u8, u16> = if v == 0 { Err(7) } else { Ok(v) };
    for x in r.iter_mut() {
        *x += 1;
    }
    put(r.unwrap_or(0));
    put(v);
}
