// RUN: => 00 00
// Failed because SELECT8_CMP16 became blocks between the copies of the arguments to registers and the call, which were not live into
// them.
#![no_std]
#![no_main]
use io::*;

fn f9(p10: &[u16], p11: &mut bool, p12: &[i16]) -> u8 {
    *p11 = (0..1).contains(&p12[(p10[(p12[0]) as usize ]) as usize ]);
    0
}

fn t86() {
    let mut v57: u8 = if  2 == 1 { 0 } else { inp(0) };
    match v57 {
        1 => {
            for x64 in (0..11u16) {
                let mut v65: bool =  true;
                let v66: u8 = f9(&[   v57 as u16, 1], &mut v65, &[  1]);
                v57 ^= { let v67 = 0; (x64 as i8).abs_diff(1) };
            }
        }
            0 => {
                let mut v70: bool = 0 < 2;
                let v71: u8 = f9(&[0, ], &mut v70, &[ 0, 0,  ]);
            }
            _ => {
            }
    }
    put(0);
}

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    t86();
}
