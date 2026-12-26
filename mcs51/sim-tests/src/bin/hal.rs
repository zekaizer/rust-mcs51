//! Drivers that only know `embedded-hal`, on pins and delays of this crate.
#![no_std]
#![no_main]
// Bits seen by the other end of the wire, then whether each wait took as long as it should.
// AT 1000 ms: xdata 7c00 = A5  01 01 01 01

use core::ops::Range;
use embedded_hal::delay::DelayNs;
use embedded_hal::digital::{InputPin, OutputPin};
use mcs51::delay::Delay;
use mcs51::reg51::*;
use mcs51_sim_tests::put;

/// Sends the bits of `byte`, highest first, and returns what `back` reads.
fn exchange(byte: u8, out: &mut impl OutputPin, back: &mut impl InputPin, delay: &mut impl DelayNs) -> u8 {
    let mut left = byte;
    let mut got = 0;
    for _ in 0..8 {
        let _ = if left & 0x80 != 0 { out.set_high() } else { out.set_low() };
        delay.delay_us(100);
        got = got << 1 | back.is_high().unwrap_or(false) as u8;
        left <<= 1;
    }
    got
}

fn takes(cycles: Range<u16>, wait: impl FnOnce(Delay<1_000_000>)) {
    TH0.write(0);
    TL0.write(0);
    TR0.set();
    wait(Delay);
    TR0.clear();
    let time = u16::from_be_bytes([TH0.read(), TL0.read()]);
    put(cycles.contains(&time) as u8);
}

mcs51::panic_code!(P1 = 0xEE);

#[mcs51::entry]
fn main() -> ! {
    put(exchange(0xA5, &mut P2.bit::<3>(), &mut P2.bit::<3>(), &mut Delay::<1_000_000>));

    TMOD.write(0x01);
    takes(1000..1040, |delay| delay.ms(1));
    takes(50_000..50_600, |delay| delay.ms(50));
    takes(20_000..20_300, |mut delay| delay.delay_ms(20));
    takes(650..900, |mut delay| delay.delay_us(650));
    mcs51::panic::halt()
}
