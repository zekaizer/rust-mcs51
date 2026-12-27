//! `io` for the host, where a stock rustc gives the expected output of a Rust case.
//! Reads the two input vectors (32 bytes) from stdin, calls `run_tests` for each and writes the output bytes to stdout.
//! A panic ends the program with an error.
use std::io::{Read, Write};
use std::sync::Mutex;

static IN: Mutex<[u8; 16]> = Mutex::new([0; 16]);
static OUT: Mutex<Vec<u8>> = Mutex::new(Vec::new());

pub fn inp(i: u8) -> u8 {
    IN.lock().unwrap()[i as usize]
}

pub fn in16(i: u8) -> u16 {
    inp(i) as u16 | (inp(i + 1) as u16) << 8
}

pub fn arr<const N: usize>() -> [u8; N] {
    core::array::from_fn(|i| inp(i as u8))
}

pub fn put(v: u8) {
    OUT.lock().unwrap().push(v)
}

pub fn put16(v: u16) {
    put(v as u8);
    put((v >> 8) as u8);
}

unsafe extern "C" {
    safe fn run_tests();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    for _ in 0..2 {
        std::io::stdin().read_exact(&mut *IN.lock().unwrap()).unwrap();
        run_tests();
    }
    let mut stdout = std::io::stdout();
    stdout.write_all(&OUT.lock().unwrap()).unwrap();
    // std flushes at the end of its own `main` only.
    stdout.flush().unwrap();
    0
}
