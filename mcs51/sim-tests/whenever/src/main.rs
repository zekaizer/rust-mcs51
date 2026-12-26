//! Whether a program gets an interrupt whenever it comes, for `run.py`.
//!
//! usage: `mcs51-whenever IMAGE BIT REGISTER VALUE`
//!
//! Runs the program in the ELF file IMAGE once for each instruction of its first milliseconds, and sets BIT, the request
//! of an interrupt, before that instruction. Each time the special function register REGISTER must get VALUE. All three
//! are hexadecimal. It takes `mcs51-emu` and not ucsim, which stops the timers in idle mode and lets an interrupt come
//! right after `setb EA`.

use std::error::Error;
use std::process::ExitCode;
use std::time::Duration;

use mcs51_emu::peripherals::Standard8052;
use mcs51_emu::{Config, Image, Machine};

const INTERRUPT_WITHIN: Duration = Duration::from_millis(2);
const VALUE_WITHIN: Duration = Duration::from_millis(20);

fn main() -> Result<ExitCode, Box<dyn Error>> {
    let arguments = std::env::args().skip(1).collect::<Vec<_>>();
    let [image, numbers @ ..] = &arguments[..] else { return Err("no image".into()) };
    let numbers = numbers.iter().map(|n| u8::from_str_radix(n, 16)).collect::<Result<Vec<_>, _>>()?;
    let [bit, register, value] = numbers[..] else { return Err("expected BIT REGISTER VALUE".into()) };

    let image = Image::read(image)?;
    let mut machine = Machine::new(Config::default(), Standard8052::default());
    machine.load(&image);
    let (mut runs, mut missed) = (0, Vec::new());
    while machine.elapsed() < INTERRUPT_WITHIN {
        let mut run = machine.clone();
        run.bus.sfr[bit & 0xf8] |= 1 << (bit & 7);
        let limit = run.elapsed() + VALUE_WITHIN;
        while run.bus.sfr[register] != value && run.elapsed() < limit {
            run.step().map_err(|fault| format!("{fault}\n{run}"))?;
        }
        if run.bus.sfr[register] != value {
            let (function, offset) = image.function_at(machine.pc).unwrap_or(("", machine.pc));
            missed.push(format!("{function}+{offset:#x} after {:?}", machine.elapsed()));
        }
        runs += 1;
        machine.step()?;
    }
    println!("{} of {runs} missed: {}", missed.len(), missed.join(", "));
    Ok(if missed.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}
