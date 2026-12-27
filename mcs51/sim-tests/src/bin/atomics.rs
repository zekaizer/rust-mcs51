//! A byte that main and a handler share without a critical section. Reading and writing it is one instruction each.
#![no_std]
#![no_main]
// AT 20 ms: xdata 7c00 = 80 01 01 00 2a

use core::sync::atomic::{AtomicBool, AtomicI8, AtomicU8, Ordering};
use mcs51::reg51::*;
use mcs51_sim_tests::{put, zero};

static READY: AtomicBool = AtomicBool::new(false);
static COUNT: AtomicU8 = AtomicU8::new(0x29);
static LEVEL: AtomicI8 = AtomicI8::new(0);
static OTHER: AtomicI8 = AtomicI8::new(1);

mcs51::panic_code!(P1 = 0xEE);

#[mcs51::interrupt(TIMER0)]
fn tick() {
    TR0.clear();
    // Only this handler writes it.
    COUNT.store(COUNT.load(Ordering::Relaxed) + 1, Ordering::Relaxed);
    READY.store(true, Ordering::Release);
}

#[inline(never)]
#[unsafe(no_mangle)]
// CODE(xdata) load: mov 130, 48; mov 131, 49; movx a, @dptr; ret
// CODE(idata) load: mov r0, 48; mov a, @r0; ret
fn load(level: &AtomicI8) -> i8 {
    level.load(Ordering::SeqCst)
}

#[inline(never)]
#[unsafe(no_mangle)]
// CODE(xdata) store: mov 130, 48; mov 131, 49; mov a, r7; movx @dptr, a; ret
// CODE(idata) store: mov r0, 48; mov a, r7; mov @r0, a; ret
fn store(level: &AtomicI8, value: i8) {
    level.store(value, Ordering::SeqCst);
}

#[mcs51::entry]
fn main() -> ! {
    let level = if zero() == 0 { &LEVEL } else { &OTHER };
    store(level, i8::MIN + zero() as i8);
    put(load(level) as u8);
    put(load(&OTHER) as u8);
    TMOD.write(2); // 8 bits
    ET0.set();
    TR0.set();
    // SAFETY: not in a critical section.
    unsafe { mcs51::interrupt::enable() };
    while !READY.load(Ordering::Acquire) {}
    put(READY.load(Ordering::Relaxed) as u8);
    READY.store(false, Ordering::Relaxed);
    put(READY.load(Ordering::Relaxed) as u8);
    put(COUNT.load(Ordering::Relaxed));
    mcs51::panic::halt()
}
