//! Addresses that are no registers, or registers that a program must not declare as safe.
#![no_std]
#![no_main]
// REJECT: special function registers have addresses from 0x80 to 0xFF
// REJECT: DPL, DPH, ACC and B hold values of the compiler and cannot be used as registers
// REJECT: a wrong value in SP, PSW or IE breaks compiled code or critical sections

mcs51::sfr! {
    unsafe {
        pub VARIABLE = 0x30;
        pub ACCUMULATOR = 0xE0;
        pub STACK = 0x81;
    }
}

#[mcs51::entry]
fn main() -> ! {
    VARIABLE.write(1);
    ACCUMULATOR.write(1);
    STACK.write(1);
    loop {}
}
