//! Tests of the firmware on the computer: `cargo test` in the folder above. They run the image that goes to the chip.
#![cfg(test)]

use std::error::Error;
use std::sync::LazyLock;
use std::time::Duration;

use mcs51_emu::peripherals::Standard8052;
use mcs51_emu::{Bit, Bus, Config, Device, Image, Machine, sfr};

static FIRMWARE: LazyLock<Image> =
    LazyLock::new(|| Image::from_cargo("..", "hello").expect("the firmware builds"));

/// The board with the firmware in it: an 8052 with its crystal, and `parts` connected to it.
fn board<D: Device>(parts: D) -> Machine<(D, Standard8052)> {
    let config = Config {
        oscillator_hz: 11_059_200,
        ..Config::default()
    };
    let mut machine = Machine::new(config, (parts, Standard8052::default()));
    machine.load(&FIRMWARE);
    machine
}

#[test]
fn greets_and_stops() -> Result<(), Box<dyn Error>> {
    let mut machine = board(());
    let stopped = machine.run_until(Duration::from_millis(100), Machine::is_halted)?;
    assert!(stopped, "still runs at {:#06x}", machine.pc);

    let (_, chip) = &machine.device;
    assert_eq!(chip.uart.sent(), b"Hello, 8051!\r\n");
    // A variable of the firmware, by its name.
    assert_eq!(machine.bus.xdata[usize::from(FIRMWARE.symbol("_SENT")?)], 14);
    Ok(())
}

/// A LED between the supply and a pin, which measures how long it is on.
struct Led {
    pin: Bit,
    clocks: u64,
}

impl Device for Led {
    fn advance(&mut self, clocks: u32, bus: &mut Bus) {
        if !bus.pins.level(self.pin) {
            self.clocks += u64::from(clocks);
        }
    }
}

#[test]
fn the_led_is_on_while_it_sends() -> Result<(), Box<dyn Error>> {
    let mut machine = board(Led {
        pin: Bit {
            address: sfr::P1,
            bit: 0,
        },
        clocks: 0,
    });
    machine.run_for(Duration::from_millis(100))?;

    let (led, _) = &machine.device;
    // 14 letters of 10 bits at 9600 baud. Timer 1 starts from 0, so its first beat takes as long as almost 3 bits.
    let bits = led.clocks * 9600 / 11_059_200;
    assert!((139..=143).contains(&bits), "{bits} bits");
    Ok(())
}
