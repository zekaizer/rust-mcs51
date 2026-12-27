// RUN: => f0 05 34 7f 80 ff
#![no_std]
#![no_main]
use io::*;

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    put(inp(0));
    put16(in16(1));
}
