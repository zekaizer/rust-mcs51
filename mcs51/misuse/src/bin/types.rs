//! Handles keep the memories and the types apart.
#![no_std]
#![no_main]
// REJECT: no method named `write` found for struct `mcs51::Code<T>`
// REJECT: the trait bound `bool: Plain` is not satisfied
// REJECT: expected `Xdata<u8>`, found `Idata<u8>`
// REJECT: `Cell<u8>` cannot be shared between threads safely

use core::cell::Cell;
use mcs51::Xdata;

mcs51::place! {
    static TABLE: Code<[u8; 2]> = [1, 2];
    static FLAG: Xdata<bool>;
    static COUNT: Idata<u8>;
}

static SHARED: Cell<u8> = Cell::new(0);

fn send(_: Xdata<u8>) {}

#[mcs51::entry]
fn main() -> ! {
    TABLE.at(0).write(1);
    send(COUNT);
    loop {}
}
