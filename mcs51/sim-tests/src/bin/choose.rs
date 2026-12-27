//! A register, a bit or a delay for each arm of a `match`. Its number is part of the instruction, so the arms cannot
//! share one.
#![no_std]
#![no_main]
// AT 20 ms: xdata 7c00 = 15 17 01 80  25 27 02 81  35 37 03 82  45 47 04 83
// AT 20 ms: xdata 7c10 = 01 00 01 00 FE  01 00 01 00 FD  01 00 01 00 FB  01 00 01 00 F7
// AT 20 ms: xdata 7c24 = 0A 0B 0C 0D  91 93  05 0A 0A  60 61 62 63 0C

use mcs51::delay::cycles;
use mcs51::reg52::*;
use mcs51::{Sfr, SfrBit};
use mcs51_sim_tests::{put, zero};

mcs51::place! {
    static LEFT: Idata<u8>;
    static RIGHT: Idata<u8>;
}

mcs51::panic_code!(P1 = 0xEE);

/// `$body` for the timer register with the number `$n`, whose addresses follow each other.
macro_rules! timer {
    ($n:expr, $register:ident => $body:expr) => {
        match $n {
            0 => { let $register = TL0; $body }
            1 => { let $register = TL1; $body }
            2 => { let $register = TH0; $body }
            _ => { let $register = TH1; $body }
        }
    };
}

#[inline(never)]
fn read(n: u8) -> u8 {
    timer!(n, r => r.read())
}
#[inline(never)]
fn write(n: u8, value: u8) {
    timer!(n, r => r.write(value))
}
#[inline(never)]
fn set_bits(n: u8, mask: u8) {
    timer!(n, r => r.set_bits(mask))
}
#[inline(never)]
fn clear_bits(n: u8) {
    timer!(n, r => r.clear_bits(0xF0))
}
#[inline(never)]
fn toggle_bits(n: u8, mask: u8) {
    timer!(n, r => r.toggle_bits(mask))
}

/// Nothing but accesses. At link time the optimizer sees a load or a store in each arm.
#[inline(never)]
fn read_odd(n: u8) -> u8 {
    match n {
        0 => TL1.read(),
        1 => TH1.read(),
        2 => RCAP2H.read(),
        _ => TH2.read(),
    }
}
#[inline(never)]
fn write_odd(n: u8, value: u8) {
    match n {
        0 => TL1.write(value),
        1 => TH1.write(value),
        2 => RCAP2H.write(value),
        _ => TH2.write(value),
    }
}
#[inline(never)]
fn wait_for_odd(n: u8) -> u8 {
    let mut turns = 8;
    while match n { 0 => TL1.read(), 1 => TH1.read(), _ => RCAP2H.read() } & turns == 0 {
        turns += 1;
    }
    turns
}

/// `$body` for the pin `$n` of port 2.
macro_rules! pin {
    ($n:expr, $pin:ident => $body:expr) => {
        match $n & 3 {
            0 => { let $pin = P2.bit::<0>(); $body }
            1 => { let $pin = P2.bit::<1>(); $body }
            2 => { let $pin = P2.bit::<2>(); $body }
            _ => { let $pin = P2.bit::<3>(); $body }
        }
    };
}

#[inline(never)]
fn is_set(n: u8) -> bool {
    pin!(n, p => p.is_set())
}
#[inline(never)]
fn set(n: u8) {
    pin!(n, p => p.set())
}
#[inline(never)]
fn clear(n: u8) {
    pin!(n, p => p.clear())
}
#[inline(never)]
fn drive(n: u8, on: bool) {
    pin!(n, p => p.write(on))
}
#[inline(never)]
fn toggle(n: u8) {
    pin!(n, p => p.toggle())
}
#[inline(never)]
fn take(n: u8) -> bool {
    pin!(n, p => p.take())
}

/// Other work in each arm, before and behind the register.
#[inline(never)]
fn arms(n: u8, value: u8) -> u8 {
    match n {
        0 => { LEFT.write(value); TL0.write(value); LEFT.read() }
        1 => { RIGHT.write(value); TL1.write(value); RIGHT.read() }
        2 => { LEFT.write(1); RIGHT.write(value); TH0.write(value); RIGHT.read() }
        _ => { TH1.write(value); LEFT.write(value); LEFT.read() }
    }
}

/// A function that is generic over the register, called for one of two.
#[inline(never)]
fn low<const A: u8>(register: Sfr<A>) -> u8 {
    register.read() & 0x0F
}
#[inline(never)]
fn wait_for<const A: u8, const N: u8>(bit: SfrBit<A, N>) {
    while bit.is_clear() {
        cycles::<20>();
    }
}

/// The register changes from turn to turn.
#[inline(never)]
fn sum(turns: u8) -> u8 {
    let mut sum = 0;
    for n in 0..turns {
        sum += if n & 1 == 0 { TL0.read() } else { TL1.read() };
        match n {
            0 => cycles::<10>(),
            1 => cycles::<700>(),
            _ => cycles::<30>(),
        }
    }
    sum
}

#[mcs51::entry]
fn main() -> ! {
    for n in zero()..4 {
        write(n, (n << 4) + 0x15);
        put(read(n));
        set_bits(n, zero() | 2);
        put(read(n));
        toggle_bits(n, (n << 4) + 0x16);
        put(read(n) + n);
        set_bits(n, 0x80 + zero());
        clear_bits(n);
        write(n, 0x80 | n);
        put(read(n));
    }
    for n in zero()..4 {
        P2.write(0);
        set(n);
        put(is_set(n) as u8);
        clear(n);
        put(is_set(n) as u8);
        drive(n, zero() == 0);
        put(take(n) as u8);
        put(take(n) as u8);
        toggle(n);
        put(!P2.read());
        P2.write(0xFF);
    }
    for n in zero()..4 {
        put(arms(n, 0x0A + n));
    }
    put(if zero() == 0 { 0x91 } else { RCAP2L.read() });
    RCAP2H.write(0x93);
    put(if zero() == 0 { RCAP2H.read() } else { RCAP2L.read() });
    TL0.write(0x15);
    TL1.write(0x1A);
    put(if zero() == 0 { low(TL0) } else { low(TL1) });
    put(if zero() != 0 { low(TL0) } else { low(TL1) });
    P2.write(0xFF);
    if zero() == 0 { wait_for(P2.bit::<4>()) } else { wait_for(P2.bit::<5>()) }
    TL0.write(3);
    TL1.write(4);
    put(sum(3 + zero()));
    for n in zero()..4 {
        write_odd(n, 0x60 + n);
        put(read_odd(n));
    }
    RCAP2H.write(0x04);
    put(wait_for_odd(2 + zero()));
    mcs51::panic::halt()
}
