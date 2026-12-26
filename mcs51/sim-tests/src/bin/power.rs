//! Idle mode keeps the program where it is. ucsim stops the timers in it, so nothing here ends it.
#![no_std]
#![no_main]
// AT 5 ms: state = Idle
// AT 5 ms: P1 = 01
// AT 5 ms: PCON = 01

use mcs51::reg51::P1;

mcs51::panic_code!(P1 = 0xEE);

#[mcs51::entry]
fn main() -> ! {
    P1.write(0x01);
    mcs51::power::idle();
    P1.write(0x02);
    mcs51::panic::halt()
}
