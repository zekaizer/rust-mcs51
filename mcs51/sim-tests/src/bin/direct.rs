//! A variable with a direct address, as each task has one, in a program with many variables in internal RAM.
#![no_std]
#![no_main]
// AT 5 ms: xdata 7c00 = 05 07 07

use mcs51::mem::Place;
use mcs51::reg51::P1;
use mcs51_sim_tests::put;

unsafe extern "Rust" {
    #[link_name = "__mcs51_direct_read"]
    fn direct_read(const_p: *mut u8) -> u8;
    #[link_name = "__mcs51_direct_write"]
    fn direct_write(const_p: *mut u8, v: u8);
}

mcs51::place! { static MANY: Idata<[u8; 60]>; }
const SAVED: *mut u8 = {
    #[unsafe(link_section = ".mcs51.data1.bss")]
    static SAVED: Place<u8> = Place::zeroed();
    (&raw const SAVED).cast_mut().cast()
};

mcs51::panic_code!(P1 = 0xEE);

#[mcs51::entry]
fn main() -> ! {
    for place in MANY {
        place.write(7);
    }
    // SAFETY: nothing else has the byte.
    unsafe { direct_write(SAVED, 5) };
    put(unsafe { direct_read(SAVED) });
    put(MANY.at(0).read());
    put(MANY.at(59).read());
    mcs51::panic::halt()
}
