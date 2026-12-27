// RUN: => f1 05 80 80
// Failed because CMP16 with SELECT16 became blocks between the copies of the arguments to registers and the call, which were not live
// into them.
#![no_std]
#![no_main]
use io::*;

#[inline(never)]
fn f9(p10: i128, p11: u8, p12: &mut u16) -> [u8; 4] {
    *p12 = p10 as u16;
    [p11, 0, 7, 0]
}

fn t40() {
    let mut v25: u16 = 1;
    let mut v26: u16 = 0 ;
    v25 = v25.saturating_add(in16(0));
    let v30: u8 = inp(0);
    let v31: [u8; 4] = f9(if inp(8)  == 1 { 0 } else { 1 }, v30, &mut v26);
    put16(v25);
}

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    t40();
}
