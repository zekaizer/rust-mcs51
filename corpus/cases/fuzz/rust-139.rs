// RUN: => 55 81 a4 df 67 3e a7 83 95 dc 13 58 56 b5 ba 23 55 81 a4 df 67 3e a7 83 95 dc 13 58 56 b5 ba a3
// Failed because the search for what a pointer means read every constant as 64 bits; this one has 128.
#![no_std]
#![no_main]
use io::*;

fn t41() {
    let mut v39: i128 = ((in16(0) as i128) << 127) ^ 0x23bab5565813dc9583a73e67dfa48155i128;
    for b in v39.to_le_bytes() {
        put(b);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    t41();
}
