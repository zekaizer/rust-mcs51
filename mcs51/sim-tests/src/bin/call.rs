//! A function that takes its arguments in registers, see `support/call.s`.
#![no_std]
#![no_main]
// AT 5 ms: xdata 7c00 = 10 11 12 13 14 15 16 17 1b 1d 1c 1a
// AT 5 ms: xdata 7c0c = e5 e4 ef ed ec eb ea e9 e8 aa 55 e8 e8 e9 e8 e9 ea eb
// AT 5 ms: P1 = ff

use mcs51::Xdata;
use mcs51::ffi::Registers;
use mcs51::reg51::P1;
use mcs51_sim_tests::{put, zero};

mcs51::panic_code!(P1 = 0xEE);

/// What the function got.
const SEEN: Xdata<[u8; 12]> = unsafe { Xdata::new(0x7B00) };

#[mcs51::entry]
fn main() -> ! {
    let n = zero();
    let all = Registers::new().a(n | 0x1A).b(n | 0x1B).dptr(n as u16 | 0x1D1C);
    let all =
        all.r0(n | 0x10).r1(n | 0x11).r2(n | 0x12).r3(n | 0x13).r4(n | 0x14).r5(n | 0x15).r6(n | 0x16).r7(n | 0x17);
    // SAFETY: the function writes to `SEEN` only.
    let returned = unsafe { all.call::<0x0033>() };
    put(SEEN.read());
    put([returned.a(), returned.b(), returned.r0(), returned.r2(), returned.r3(), returned.r4()]);
    put([returned.r5(), returned.r6(), returned.r7()]);
    put(returned.dptr());
    put(returned.u8());
    put(returned.u16());
    put(returned.u32());
    mcs51::panic::halt()
}
