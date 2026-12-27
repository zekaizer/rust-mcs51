//! A byte is atomic to read and to write. To read and change it takes a critical section, and so does all that is larger.
#![no_std]
#![no_main]
// REJECT: no method named `fetch_add` found for struct `Atomic<T>`
// REJECT: no method named `swap` found for struct `Atomic<T>`
// REJECT: no method named `compare_exchange` found for struct `Atomic<T>`

use core::sync::atomic::{AtomicBool, AtomicI8, AtomicU8, Ordering::SeqCst};

static COUNT: AtomicU8 = AtomicU8::new(0);
static FLAG: AtomicBool = AtomicBool::new(false);
static LEVEL: AtomicI8 = AtomicI8::new(0);

#[mcs51::entry]
fn main() -> ! {
    COUNT.fetch_add(1, SeqCst);
    FLAG.swap(true, SeqCst);
    let _ = LEVEL.compare_exchange(0, 1, SeqCst, SeqCst);
    loop {}
}
