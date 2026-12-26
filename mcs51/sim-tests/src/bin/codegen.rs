//! The instructions that single operations compile to.
#![no_std]
#![no_main]
// AT 1 ms: P1 = ff

use mcs51::reg51::*;
use mcs51::{Code, Idata, Xdata};

mcs51::panic_code!(P1 = 0xEE);

/// Functions that stay in the image under their own names.
macro_rules! keep {
    ($($name:ident($($arg:ident: $t:ty),*) $(-> $r:ty)? $body:block)*) => {
        $(#[unsafe(no_mangle)] #[inline(never)] extern "C" fn $name($($arg: $t),*) $(-> $r)? $body)*
        #[mcs51::entry]
        fn main() -> ! {
            mcs51::place! { static KEPT: Xdata<u16>; }
            $(KEPT.write($name as *const () as u16);)*
            mcs51::panic::halt()
        }
    };
}

keep! {
    // CODE sfr_write_constant: mov 144, #85; ret
    sfr_write_constant() { P1.write(0x55) }
    // CODE sfr_read: mov a, 160; ret
    sfr_read() -> u8 { P2.read() }
    // CODE sfr_set_bits: orl 144, #1; ret
    sfr_set_bits() { P1.set_bits(1) }
    // CODE sfr_clear_bits: anl 144, #254; ret
    sfr_clear_bits() { P1.clear_bits(1) }
    // CODE sfr_toggle_bits: xrl 144, #1; ret
    sfr_toggle_bits() { P1.toggle_bits(1) }
    // CODE sfr_set_variable: mov a, r7; orl 144, a; ret
    sfr_set_variable(mask: u8) { P1.set_bits(mask) }
    // CODE bit_set: setb 140; ret
    bit_set() { TR0.set() }
    // CODE bit_clear: clr 140; ret
    bit_clear() { TR0.clear() }
    // CODE bit_toggle: cpl 147; ret
    bit_toggle() { P1.bit::<3>().toggle() }
    // CODE delay: mov r0, #24; djnz r0, @1; nop; ret
    delay() { mcs51::delay::cycles::<50>() }
    // CODE xdata_read: mov dptr, #32768; movx a, @dptr; ret
    xdata_read() -> u8 { unsafe { Xdata::<u8>::new(0x8000) }.read() }
    // CODE xdata_write: mov dptr, #32768; mov a, #5; movx @dptr, a; ret
    xdata_write() { unsafe { Xdata::<u8>::new(0x8000) }.write(5) }
    // CODE xdata_read_u16: mov dptr, #32768; movx a, @dptr; mov 48, a; inc dptr; movx a, @dptr; mov 49, a; ret
    xdata_read_u16() -> u16 { unsafe { Xdata::<u16>::new(0x8000) }.read() }
    // CODE xdata_write_u16: mov dptr, #32768; mov a, 48; movx @dptr, a; inc dptr; mov a, 49; movx @dptr, a; ret
    xdata_write_u16(v: u16) { unsafe { Xdata::<u16>::new(0x8000) }.write(v) }
    // CODE idata_read: mov r0, #144; mov a, @r0; ret
    idata_read() -> u8 { unsafe { Idata::<u8>::new(0x90) }.read() }
    // CODE code_read: mov dptr, #57344; clr a; movc a, @a+dptr; ret
    code_read() -> u8 { unsafe { Code::<u8>::new(0xe000) }.read() }
    // CODE idata_write: mov r0, #144; mov @r0, #5; ret
    idata_write() { unsafe { Idata::<u8>::new(0x90) }.write(5) }
    // WANT take: mov a, #1; jbc 153, @3; clr a; ret
    take() -> bool { TI.take() }
    // WANT wait: jnb 153, @0; ret
    wait() { while TI.is_clear() {} }
    // WANT if_set: jnb 153, @2; setb 144; ret
    if_set() { if TI.is_set() { P1.bit::<0>().set() } }
    // WANT copy: mov c, 153; mov 144, c; ret
    copy() { P1.bit::<0>().write(TI.is_set()) }
    // CODE save: mov a, #1; jbc 175, @3; clr a; jz @6; setb 175; ret; ret
    save() { critical_section::with(|_| ()) }
}
