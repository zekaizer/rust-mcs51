//! The peripherals of the 8051 and the 8052.

mod external_interrupt;
mod ports;

pub use external_interrupt::{ExternalInterrupt, ExternalInterruptConfig};
pub use ports::Ports;

/// Plays the processor and lets time pass, for a device alone.
#[cfg(test)]
trait Bench {
    /// Lets machine cycles pass, one [`Device::advance`](crate::Device::advance) for each.
    fn pass_cycles(&mut self, cycles: u32);
    /// One [`Device::advance`](crate::Device::advance).
    fn pass_clocks(&mut self, clocks: u32);
    fn program_writes(&mut self, address: u8, value: u8);
    fn program_reads(&mut self, address: u8) -> u8;
    fn requests(&self) -> u32;
    fn enter_handler(&mut self, number: u8);
}

#[cfg(test)]
impl<D: crate::Device> Bench for crate::Machine<D> {
    fn pass_cycles(&mut self, cycles: u32) {
        for _ in 0..cycles {
            self.pass_clocks(12);
        }
    }

    fn pass_clocks(&mut self, clocks: u32) {
        self.bus.clock += u64::from(clocks);
        self.device.advance(clocks, &mut self.bus);
    }

    fn program_writes(&mut self, address: u8, value: u8) {
        if !self.device.write_sfr(address, value, &mut self.bus) {
            self.bus.sfr[address] = value;
        }
    }

    fn program_reads(&mut self, address: u8) -> u8 {
        self.device.read_sfr(address, false, &mut self.bus).unwrap_or(self.bus.sfr[address])
    }

    fn requests(&self) -> u32 {
        self.device.interrupts(&self.bus)
    }

    fn enter_handler(&mut self, number: u8) {
        self.device.enter_interrupt(number, &mut self.bus);
    }
}
