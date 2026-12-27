//! `mcs51-emu FILE` runs a program for the 8051 and shows what it sends over the serial port. As the runner of cargo it
//! makes `cargo run` work in a firmware project.

use std::error::Error;
use std::io::{self, BufWriter, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;
use std::{env, iter};

use mcs51_emu::peripherals::Standard8052;
use mcs51_emu::{Config, Image, Machine, sfr};

const HELP: &str = "\
usage: mcs51-emu FILE [--time SECONDS] [--dump]
       mcs51-emu --version

Runs the program in FILE, an ELF file or an Intel HEX file, on an 8052 at 12 MHz with nothing connected to it. What it
sends over the serial port goes to stdout, everything else to stderr.

The run ends when the program stops, which is when it jumps to itself or sleeps and no interrupt is enabled that could
wake it. With --time it ends at the latest after so many seconds of the 8052, which are not those of the computer.

With --dump it prints the registers, the highest value of the stack pointer, internal RAM and XDATA at the end, 16 bytes
in a line with the address of the first one.

The memory of the chip is that of the profile (mcs51.toml) with which mcs51-ld linked the ELF file. Any other file gets
256 bytes of internal RAM and 64 KiB of XDATA.

exit status: 0  the program stopped, or the time was over
             1  it did something that no program for this chip may do
             2  there is no program to run, or stdout is closed
";

fn main() -> ExitCode {
    let mut arguments = env::args_os().skip(1);
    let (mut file, mut limit, mut dump) = (None, Duration::MAX, false);
    while let Some(argument) = arguments.next() {
        match argument.to_str() {
            Some("--help") => {
                print!("{HELP}");
                return ExitCode::SUCCESS;
            }
            Some("--version") => {
                println!("mcs51-emu {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            Some("--time") => match arguments.next().as_ref().and_then(|time| seconds(time.to_str()?)) {
                Some(time) => limit = time,
                None => return usage(),
            },
            Some("--dump") => dump = true,
            Some(option) if option.starts_with('-') => return usage(),
            _ if file.is_some() => return usage(),
            _ => file = Some(PathBuf::from(argument)),
        }
    }
    let Some(file) = file else { return usage() };

    let image = match Image::read(file) {
        Ok(image) => image,
        Err(error) => return cannot_run(&error),
    };
    match run(&image, limit, dump) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => cannot_run(&error),
    }
}

fn seconds(text: &str) -> Option<Duration> {
    Duration::try_from_secs_f64(text.parse().ok()?).ok()
}

fn usage() -> ExitCode {
    eprint!("{HELP}");
    ExitCode::from(2)
}

fn cannot_run(error: &(dyn Error + 'static)) -> ExitCode {
    let causes = iter::successors(Some(error), |&error| error.source()).map(ToString::to_string);
    eprintln!("error: {}", causes.collect::<Vec<_>>().join(": "));
    ExitCode::from(2)
}

/// How long the serial port gets to finish its last byte when the program has stopped: 11 bits at 110 baud.
const LAST_BYTE: Duration = Duration::from_millis(100);

/// Runs the program and says on stderr how it ended: `false` with a fault. An error is one of stdout.
fn run(image: &Image, limit: Duration, dump: bool) -> io::Result<bool> {
    let mut machine = Machine::new(config(image), Standard8052::default());
    machine.load(image);

    let mut stdout = io::stdout().lock();
    let mut shown = 0;
    let mut show = |machine: &Machine<Standard8052>| {
        let sent = &machine.device.uart.sent()[shown..];
        if sent.is_empty() {
            return Ok(());
        }
        shown += sent.len();
        stdout.write_all(sent)?;
        stdout.flush()
    };
    let mut written = Ok(());
    let mut calls = Calls::default();
    let mut end = machine.run_until(limit, |machine| {
        calls.follow(machine);
        written = show(machine);
        written.is_err() || machine.is_halted()
    });
    written?;

    let time = machine.elapsed();
    if end == Ok(true) {
        end = machine.run_for(LAST_BYTE).map(|()| true);
        show(&machine)?;
    }

    let place = |address| place(image, address);
    match &end {
        Ok(true) => eprintln!("the program stops at {} after {time:.1?}", place(machine.pc)),
        Ok(false) => eprintln!("{limit:?} are over, the program is at {}", place(machine.pc)),
        Err(fault) => {
            eprintln!("error: {fault}");
            if let Some((name, offset)) = image.function_at(fault.pc()) {
                eprintln!("in {name}+{offset:#x}");
            }
            for (_, address) in calls.open.iter().rev() {
                eprintln!("from {}", place(*address));
            }
            eprintln!("{machine}");
        }
    }
    if dump {
        print_state(&machine)?;
    }
    Ok(end.is_ok())
}

fn print_state<D>(machine: &Machine<D>) -> io::Result<()> {
    let mut out = BufWriter::new(io::stderr().lock());
    writeln!(out, "{}\nhighest sp={:#04x}", machine.registers(), machine.stack_peak)?;
    let bytes = |row: &[u8]| row.iter().map(|byte| format!(" {byte:02x}")).collect::<String>();
    for (row, address) in machine.bus.iram.chunks(16).zip((0..).step_by(16)) {
        writeln!(out, "iram {address:#04x}:{}", bytes(row))?;
    }
    for (row, address) in machine.bus.xdata.chunks(16).zip((0..).step_by(16)) {
        writeln!(out, "xdata {address:#06x}:{}", bytes(row))?;
    }
    out.flush()
}

/// The 8052 with the memory of the chip, which `mcs51-ld` leaves in the symbols of the ELF file.
fn config(image: &Image) -> Config {
    let symbol = |name: &str| image.symbol(name).ok();
    let Some(iram_size) = symbol("__mcs51_iram_size") else {
        return Config::default();
    };
    let range = |i| Some(symbol(&format!("__mcs51_xdata_{i}_first"))?..=symbol(&format!("__mcs51_xdata_{i}_last"))?);
    Config { iram_size: usize::from(iram_size).min(256), xdata: (0..).map_while(range).collect(), ..Config::default() }
}

/// An address in program memory with the function it is in.
fn place(image: &Image, address: u16) -> String {
    match image.function_at(address) {
        Some((name, 0)) => format!("{address:#06x} ({name})"),
        Some((name, offset)) => format!("{address:#06x} ({name}+{offset:#x})"),
        None => format!("{address:#06x}"),
    }
}

/// The calls and interrupts that have not returned.
#[derive(Default)]
struct Calls {
    /// The stack pointer before each one, and the address of the instruction.
    open: Vec<(u8, u16)>,
    /// The stack pointer and the program counter one step ago.
    sp: u8,
    pc: u16,
}

impl Calls {
    /// Looks at the machine after each step.
    fn follow<D>(&mut self, machine: &Machine<D>) {
        let sp = machine.bus.sfr[sfr::SP];
        while self.open.last().is_some_and(|(before, _)| sp <= *before) {
            self.open.pop();
        }
        if sp == self.sp.wrapping_add(2) {
            // A call leaves the address behind itself on the stack, an interrupt that of the next instruction. If
            // something else is there, the program has set the stack pointer.
            let stack = |address: u8| machine.bus.iram[usize::from(address)];
            let back = u16::from_le_bytes([stack(sp.wrapping_sub(1)), stack(sp)]);
            if back.wrapping_sub(self.pc) <= 3 {
                self.open.push((self.sp, self.pc));
            }
        }
        (self.sp, self.pc) = (sp, machine.pc);
    }
}
