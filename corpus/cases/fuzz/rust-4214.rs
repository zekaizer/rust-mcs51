// RUN -O1: => 00 00 00 00 00 00 00 00
// Failed because the SLP vectorizer divides four bytes as <4 x i8>, and getSetCCResultType had no answer for vectors.
#![no_std]
#![no_main]
use io::*;

fn t33() {
    let mut v6: [u8; 4] = [2, 0, 0, 1];
    v6 = core::array::from_fn::<_, 4, _>(|i31| inp(8) / 100);
    for o32 in v6 {
        put(o32);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    t33();
}
