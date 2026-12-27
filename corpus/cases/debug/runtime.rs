// Runtime functions that only code generation calls: nothing names them before LTO, and cargo puts the bitcode of
// compiler_builtins in front of the runtime library.
// RUN: => 9e 0e 08 29 6c 99 19 05 83 fc
// RUN: -Copt-level=0 -Cdebuginfo=2 => 9e 0e 08 29 6c 99 19 05 83 fc
#![no_std]
#![no_main]
use io::*;

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    let word = u32::from_le_bytes([inp(0), inp(1), inp(2), inp(3)]);
    put16((word / 10 >> 16) as u16);
    put((word % 10) as u8);
    put16((word.wrapping_mul(7) >> 8) as u16);
}
