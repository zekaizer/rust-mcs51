// RUN(xdata): => 02 02 02 02 02 02 02 02
// REJECT(idata): => stack needs
//
// The frame of `twos` does not fit any more. It is allocated by adding to SP, which goes on at 0, so the highest SP looks
// harmless.
#![no_std]
#![no_main]
use io::*;

static ONES: [u32; 8] = [1; 8];

#[inline(never)]
fn twos(words: &mut [i32], distance: &(bool, u8), bytes: &[u8]) -> [u8; 8] {
    words.rotate_left(distance.1 as usize % words.len());
    ONES.map(|_| {
        [0, 0, bytes[1], 2].into_iter().enumerate().map(|_| 0).reduce(|_, _| 0);
        2
    })
}

#[inline(never)]
fn test() {
    let mut words: [i32; 16] = core::array::from_fn(|_| 0);
    let result = twos(&mut words, &(false, inp(4)), &[0, 1, 0, 0]);
    for byte in words.iter().flat_map(|word| word.to_le_bytes()) {
        core::hint::black_box(byte);
    }
    for byte in result {
        put(byte);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    test();
}
