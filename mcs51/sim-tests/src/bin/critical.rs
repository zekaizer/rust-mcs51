//! Critical sections put `EA` back to what it was.
#![no_std]
#![no_main]
// AT 5 ms: xdata 7c00 = 00 00 00 00  01 00 00 00 01  2A 05
// AT 5 ms: IE = 02

use core::cell::{Cell, RefCell};
use critical_section::Mutex;
use mcs51::interrupt;
use mcs51::reg51::*;
use mcs51_sim_tests::put;

static CELL: Mutex<Cell<u8>> = Mutex::new(Cell::new(40));
static REF_CELL: Mutex<RefCell<[u8; 3]>> = Mutex::new(RefCell::new([1, 2, 3]));

mcs51::panic_code!(P1 = 0xEE);

#[mcs51::entry]
fn main() -> ! {
    let state = || put(interrupt::is_enabled() as u8);
    let nested = || {
        state();
        critical_section::with(|_| {
            state();
            critical_section::with(|_| state());
            // The inner section must not have enabled them.
            state();
        });
    };
    nested(); // disabled: stays disabled
    unsafe { interrupt::enable() };
    nested(); // enabled: enabled again
    state();
    interrupt::disable();

    critical_section::with(|cs| CELL.borrow(cs).update(|v| v + 1));
    critical_section::with(|cs| CELL.borrow(cs).update(|v| v + 1));
    put(critical_section::with(|cs| CELL.borrow(cs).get()));
    critical_section::with(|cs| REF_CELL.borrow_ref_mut(cs)[1] += 3);
    put(critical_section::with(|cs| REF_CELL.borrow_ref(cs)[1]));
    ET0.set();
    mcs51::panic::halt()
}
