// An interrupt handler in Rust: an ordinary `extern "C" fn`, named by a static in the section of its vector. The main
// program computes with the timer running, and must get what it got without interrupts.
// The input is volatile, so the compiler cannot know that a result is the same as before.
// Expected: 01 when all results agree, 01 when the handler saw its own state right and ran at least 255 times.
// RUN: => 01 01
// RUN: -Cdebuginfo=2 => 01 01
// RUN: --cfg shared => 01 01
// RUN: --cfg shared -Ccodegen-units=8 -Clto=off => 01 01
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
fn set_ticks(n: u8) {
    unsafe { (&raw mut TICKS).write_volatile(n) }
}
static mut LAST: Option<u32> = None;
static mut GOOD: bool = true;

fn step(old: Option<u32>) -> Option<u32> {
    match old {
        Some(x) => Some(x.wrapping_mul(0x0101_0101) ^ 0x5a),
        None => Some(1),
    }
}

extern "C" fn tick() {
    // The only code that uses LAST while the timer runs.
    unsafe {
        let next = step(LAST);
        GOOD &= next == step(LAST) && next != LAST;
        LAST = next;
    }
    set_ticks(ticks().saturating_add(1));
}

#[used]
#[unsafe(link_section = ".mcs51.vector.1")]
static VECTOR: extern "C" fn() = tick;

#[inline(never)]
fn work(seed: u8) -> (u16, u16) {
    let mut a = seed as u16 | 0x1200;
    let mut b = !a;
    let mut c = 0x8001u16;
    let mut n = 0u8;
    while n < 8 {
        let t = a.wrapping_add(b.rotate_left((n & 7) as u32));
        b ^= c;
        c = c.wrapping_sub(a) >> 1;
        a = t ^ (c << (n & 3));
        if let Some(d) = b.checked_div(c & 0xff) {
            a = a.wrapping_add(d);
        }
        n += 1;
    }
    (a ^ c, b)
}

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    // With another use, the handler stays an ordinary function that the interrupt calls.
    #[cfg(shared)]
    tick();
    let want = [work(inp(0)), work(inp(1))];
    set_ticks(0);
    start_timer(0x20);
    let same = work(inp(0)) == want[0] && work(inp(1)) == want[1];
    stop_timer();
    put(same as u8);
    put((ticks() == 255 && unsafe { (&raw const GOOD).read_volatile() }) as u8);
}
