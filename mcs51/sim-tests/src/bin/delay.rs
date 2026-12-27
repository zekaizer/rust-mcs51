//! `delay::cycles` against timer 0, which counts machine cycles.
#![no_std]
#![no_main]
// The time between `setb TR0` and `clr TR0` is one cycle more than the delay.
// AT 1000 ms: xdata 7c00 = 0000 0100 0200 0400 0500 0600 0101 0102 0402 0502 E703 1027 60EA FFFF
// 131,586 is the longest loop of two counters, the others need three. Times modulo 65,536.
// AT 1000 ms: xdata 7c1c = 0202 0302 0402 C003

use mcs51::delay;
use mcs51::reg51::*;
use mcs51_sim_tests::put;

mcs51::panic_code!(P1 = 0xEE);

#[mcs51::entry]
fn main() -> ! {
    TMOD.write(0x01); // timer 0 counts 16 bits
    macro_rules! measure {
        ($($n:literal)*) => { $(
            TH0.write(0);
            TL0.write(0);
            TR0.set();
            delay::cycles::<$n>();
            TR0.clear();
            put((TL0.read() as u16 | (TH0.read() as u16) << 8).wrapping_sub(1));
        )* };
    }
    measure!(0 1 2 4 5 6 257 513 516 517 999 10_000 60_000 65_535);
    measure!(131_586 131_587 131_588 197_568);
    mcs51::panic::halt()
}
