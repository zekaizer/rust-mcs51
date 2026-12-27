//! The registers of the 8052: those of the 8051 and timer 2.

pub use crate::reg51::*;
use crate::sfr::SfrBit;

crate::sfr! {
    // SAFETY: the addresses are those of the 8052.
    unsafe {
        /// Timer 2: mode, run bit and flags
        pub T2CON = 0xC8 {
            TF2 = 7, EXF2 = 6, RCLK = 5, TCLK = 4, EXEN2 = 3, TR2 = 2, C_T2 = 1, CP_RL2 = 0
        };
        /// Reload or capture value of timer 2, low byte
        pub RCAP2L = 0xCA;
        /// Reload or capture value of timer 2, high byte
        pub RCAP2H = 0xCB;
        /// Timer 2, low byte
        pub TL2 = 0xCC;
        /// Timer 2, high byte
        pub TH2 = 0xCD;
    }
}

/// Bit 5 of `IE`: the interrupt of timer 2.
pub const ET2: SfrBit<0xA8, 5> = unsafe { SfrBit::new() };
/// Bit 5 of `IP`: priority of the interrupt of timer 2.
pub const PT2: SfrBit<0xB8, 5> = unsafe { SfrBit::new() };
/// Bit 1 of `P1`: capture or reload of timer 2 from outside.
pub const T2EX: SfrBit<0x90, 1> = unsafe { SfrBit::new() };
/// Bit 0 of `P1`: the clock input of timer 2.
pub const T2: SfrBit<0x90, 0> = unsafe { SfrBit::new() };
