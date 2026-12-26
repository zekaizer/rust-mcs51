//! `embedded-hal` for port pins. There is no `StatefulOutputPin`: it asks for the value written to a pin, and reading a
//! bit of a port gives the level of the pin.

use crate::SfrBit;
use core::convert::Infallible;
use embedded_hal::digital::{ErrorType, InputPin, OutputPin};

impl<const A: u8, const N: u8> ErrorType for SfrBit<A, N> {
    type Error = Infallible;
}

impl<const A: u8, const N: u8> OutputPin for SfrBit<A, N> {
    #[inline(always)]
    fn set_low(&mut self) -> Result<(), Infallible> {
        self.clear();
        Ok(())
    }
    #[inline(always)]
    fn set_high(&mut self) -> Result<(), Infallible> {
        self.set();
        Ok(())
    }
}

/// An input pin works only while 1 is written to it.
impl<const A: u8, const N: u8> InputPin for SfrBit<A, N> {
    #[inline(always)]
    fn is_high(&mut self) -> Result<bool, Infallible> {
        Ok(self.is_set())
    }
    #[inline(always)]
    fn is_low(&mut self) -> Result<bool, Infallible> {
        Ok(self.is_clear())
    }
}
