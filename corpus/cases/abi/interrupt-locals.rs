// Locals behind references in a handler and in the program it interrupts. Wherever the backend keeps them, neither side
// may see the other's. With `--cfg shared` both run the same function, which can then be active twice.
// The input is volatile, so the compiler cannot know that a result is the same as before.
// Expected: 01 when the program got what it gets without interrupts, 01 when the handler always got the same and ran at
// least 255 times.
// RUN: => 01 01
// RUN: --cfg shared => 01 01
#![no_std]
#![no_main]
include!("../../support/abi.rs");

unsafe extern "Rust" {
    safe fn start_timer(reload: u8);
    safe fn stop_timer();
}

static mut TICKS: u8 = 0;
fn ticks() -> u8 {
    unsafe { (&raw const TICKS).read_volatile() }
}
static mut GOOD: bool = true;

#[inline(never)]
fn mix(a: &mut [u8; 6], by: &u8) {
    let mut i = 0;
    while i < 6 {
        a[i] = a[i].rotate_left(1) ^ a[(i + 1) % 6].wrapping_add(*by);
        i += 1;
    }
}

macro_rules! digest {
    ($name:ident) => {
        #[inline(never)]
        fn $name(seed: u8) -> u16 {
            let (mut a, mut k) = ([seed; 6], seed ^ 0x35);
            let mut n = 0;
            while n < 4 {
                mix(&mut a, &k);
                core::mem::swap(&mut a[2], &mut k);
                n += 1;
            }
            u16::from_le_bytes([a[0] ^ a[3] ^ k, a[1] ^ a[4]])
        }
    };
}
digest!(digest);
#[cfg(not(shared))]
digest!(digest_of_handler);
#[cfg(shared)]
use digest as digest_of_handler;

static mut WANT: u16 = 0;
extern "C" fn tick() {
    unsafe {
        GOOD &= digest_of_handler(0x5c) == (&raw const WANT).read_volatile();
        (&raw mut TICKS).write_volatile(ticks().saturating_add(1));
    }
}

#[used]
#[unsafe(link_section = ".mcs51.vector.1")]
static VECTOR: extern "C" fn() = tick;

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    unsafe {
        (&raw mut WANT).write_volatile(digest_of_handler(0x5c));
        (&raw mut TICKS).write_volatile(0);
    }
    let want = [digest(inp(0)), digest(inp(1))];
    start_timer(0x20);
    let same = digest(inp(0)) == want[0] && digest(inp(1)) == want[1];
    stop_timer();
    put(same as u8);
    put((ticks() == 255 && unsafe { (&raw const GOOD).read_volatile() }) as u8);
}
