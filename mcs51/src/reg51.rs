//! The registers every 8051 has, under the names of the data sheets.

use crate::sfr::{SfrBit, UnsafeSfrBit};

crate::sfr! {
    // SAFETY: the addresses are those of the 8051, which every member of the family keeps.
    unsafe {
        /// Port 0
        pub P0 = 0x80;
        /// Stack pointer
        pub unsafe SP = 0x81;
        /// Power control: idle, power-down and the double baud rate
        pub PCON = 0x87;
        /// Timers 0 and 1: run bits and flags; external interrupts: flags and trigger
        pub TCON = 0x88 { TF1 = 7, TR1 = 6, TF0 = 5, TR0 = 4, IE1 = 3, IT1 = 2, IE0 = 1, IT0 = 0 };
        /// Modes of the timers 0 and 1
        pub TMOD = 0x89;
        /// Timer 0, low byte
        pub TL0 = 0x8A;
        /// Timer 1, low byte
        pub TL1 = 0x8B;
        /// Timer 0, high byte
        pub TH0 = 0x8C;
        /// Timer 1, high byte
        pub TH1 = 0x8D;
        /// Port 1
        pub P1 = 0x90;
        /// Serial port: mode and flags
        pub SCON = 0x98 { SM0 = 7, SM1 = 6, SM2 = 5, REN = 4, TB8 = 3, RB8 = 2, TI = 1, RI = 0 };
        /// Serial port: the byte received when read, the byte to send when written
        pub SBUF = 0x99;
        /// Port 2
        pub P2 = 0xA0;
        /// Interrupt enable. Writing it is unsafe because it holds [`EA`]; the other bits are safe on their own.
        pub unsafe IE = 0xA8;
        /// Port 3 and the names of its pins
        pub P3 = 0xB0 { RD = 7, WR = 6, T1 = 5, T0 = 4, INT1 = 3, INT0 = 2, TXD = 1, RXD = 0 };
        /// Interrupt priority
        pub IP = 0xB8 { PS = 4, PT1 = 3, PX1 = 2, PT0 = 1, PX0 = 0 };
        /// Program status word: flags and the selected register bank
        pub unsafe PSW = 0xD0;
    }
}

/// Bit 7 of `IE`: all interrupts. Setting it is unsafe because it ends a critical section from within. See
/// [`interrupt::enable`](crate::interrupt::enable).
pub const EA: UnsafeSfrBit<0xA8, 7> = unsafe { UnsafeSfrBit::new() };
/// Bit 4 of `IE`: the serial port interrupt.
pub const ES: SfrBit<0xA8, 4> = unsafe { SfrBit::new() };
/// Bit 3 of `IE`: the interrupt of timer 1.
pub const ET1: SfrBit<0xA8, 3> = unsafe { SfrBit::new() };
/// Bit 2 of `IE`: external interrupt 1.
pub const EX1: SfrBit<0xA8, 2> = unsafe { SfrBit::new() };
/// Bit 1 of `IE`: the interrupt of timer 0.
pub const ET0: SfrBit<0xA8, 1> = unsafe { SfrBit::new() };
/// Bit 0 of `IE`: external interrupt 0.
pub const EX0: SfrBit<0xA8, 0> = unsafe { SfrBit::new() };
