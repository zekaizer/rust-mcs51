//! Iterators, closures and references to locals on top of the handles.
//!
//! The backend refuses the address of a local that leaves its function, until it places locals as ADR 0003 says.
#![no_std]
#![no_main]
// XFAIL: IDATA stack pointer escapes
// AT 20 ms: xdata 7c00 = 02 04 06 08  14  03  01

use core::cell::{Cell, RefCell};
use critical_section::Mutex;
use mcs51::reg51::P1;
use mcs51::{Code, Xdata};
use mcs51_sim_tests::put;

mcs51::place! {
    static FROM: Code<[u8; 4]> = [1, 2, 3, 4];
    static TO: Xdata<[u8; 4]>;
    static COPY: Xdata<[u8; 4]>;
}

static STATE: Mutex<RefCell<Option<u8>>> = Mutex::new(RefCell::new(None));

#[inline(never)]
fn double(values: &mut [u8]) {
    values.iter_mut().for_each(|v| *v *= 2);
}

mcs51::panic_code!(P1 = 0xEE);

#[mcs51::entry]
fn main() -> ! {
    let mut local = [0; 4];
    for (to, from) in local.iter_mut().zip(FROM) {
        *to = from;
    }
    double(&mut local);
    TO.iter().zip(COPY).zip(local).for_each(|((a, b), value)| {
        a.write(value);
        b.write(a.read());
    });
    COPY.iter().for_each(|place| put(place.read()));
    put(TO.iter().map(Xdata::read).sum::<u8>());

    let count = Cell::new(0u8);
    FROM.iter().filter(|v| v % 2 == 1).for_each(|_| count.update(|n| n + 1));
    critical_section::with(|cs| *STATE.borrow_ref_mut(cs) = Some(count.get()));
    put(critical_section::with(|cs| STATE.borrow_ref_mut(cs).take()).map_or(0, |n| n + 1));
    put(critical_section::with(|cs| STATE.borrow_ref(cs).is_none()) as u8);
    mcs51::panic::halt()
}
