// RUN: => 00 00 00 00
// Failed because the memory model did not know a select between the addresses of two locals.
#![no_std]
#![no_main]
use io::*;

const T1: [i16; 4] = [0, 0, 0, 1];

fn t60() {
    let mut v8: u32 = 0;
    let v10: [u8; 6] = if 0 == 1 { [0; 6] } else { core::array::from_fn::<_, 6, _>(|i11| 0) };
    for x12 in T1 {
        (match 0 {
                    0 => {
                        v8 = v10.iter().map(|&x19| u32::from(v10.iter().filter(|&&x20| 1  == 1).scan(0, |s21, &x20| { *s21 = match v8 { 6..=29 => T1[(x20 ) as usize],  0 => *s21, n23 => x12 }; Some(0) }).scan(0, |s24, x22| Some(0)).fold(x12 as u16, |a26, x25| 0 ))).sum::<u32>();
                    }
                    _ => {
                    }
                })
    }
    put16(0);
}

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    t60();
}
