//! What can break other code needs `unsafe`.
#![no_std]
#![no_main]
// REJECT: call to unsafe function `UnsafeSfrBit::<A, N>::set` is unsafe
// REJECT: call to unsafe function `UnsafeSfr::<A>::write` is unsafe
// REJECT: call to unsafe function `enable` is unsafe
// REJECT: call to unsafe function `Xdata::<T>::new` is unsafe

use mcs51::reg51::{EA, IE};

#[mcs51::entry]
fn main() -> ! {
    EA.set();
    IE.write(0x82);
    mcs51::interrupt::enable();
    mcs51::Xdata::<u8>::new(0x8000).write(1);
    loop {}
}
