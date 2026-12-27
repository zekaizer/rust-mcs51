// The runtime library has no functions for f64. The build has to say so.
// REJECT: => unsupported library call operation
#![no_std]
#![no_main]
use io::*;

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    put((in16(0) as f64 * 0.1) as u8);
}
