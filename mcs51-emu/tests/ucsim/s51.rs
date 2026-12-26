//! Runs a program in ucsim.

use std::collections::BTreeMap;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::{env, fs, process};

use mcs51_emu::Image;
use mcs51_emu::sfr::{self, ACC, PSW};

use crate::state::{PORTS, State};

/// The type of the simulated chip. The type `8052` is the same without the idle mode.
const CPU: &str = "C52";

/// How many different contents RAM can have at the start.
const SEEDS: u32 = 16;

/// Where a run ends.
#[derive(Clone, Copy, Debug)]
pub enum End {
    /// Before the instruction at `address`, which must come within `limit` clocks.
    Before { address: u16, limit: u64 },
    /// After the first instruction that ends at this clock or later.
    Clock(u64),
}

/// What ucsim says about a run.
pub struct Run {
    pub end: State,
    /// The instruction at the program counter at the end, disassembled.
    pub next: String,
    /// What the program has sent over the serial port.
    pub sent: Vec<u8>,
}

/// The version of ucsim, or `None` if there is no `s51`.
pub fn version() -> Result<Option<String>, String> {
    match Command::new("s51").arg("-v").output() {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("s51: {error}")),
        Ok(output) => Ok(Some(String::from_utf8_lossy(&output.stdout).trim().to_string())),
    }
}

/// A file for `s51`, which goes with the value.
pub struct File(PathBuf);

impl File {
    /// The program as a file in the format of Intel HEX.
    pub fn of(image: &Image) -> File {
        File::new("ihx", &hex(image))
    }

    fn new(extension: &str, contents: &str) -> File {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let name = format!("ucsim-{}-{}.{extension}", process::id(), COUNT.fetch_add(1, Ordering::Relaxed));
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        fs::write(&path, contents).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        File(path)
    }
}

impl Drop for File {
    fn drop(&mut self) {
        fs::remove_file(&self.0).expect("the file is ours");
    }
}

/// The state after the reset. `seed` decides what RAM holds, and there are only a few different ones.
pub fn start(seed: u32) -> Result<State, String> {
    static KNOWN: Mutex<BTreeMap<u32, State>> = Mutex::new(BTreeMap::new());
    let mut known = KNOWN.lock().unwrap();
    if let Some(state) = known.get(&(seed % SEEDS)) {
        return Ok(state.clone());
    }
    let state = simulate(None, seed, &[])?.end;
    known.insert(seed % SEEDS, state.clone());
    Ok(state)
}

/// What is outside the chip pulls the pins of P0 to P3 low where these bytes have a 0.
pub type Levels = [u8; 4];

/// Runs `file` from the state [`start`].
pub fn run(file: &File, seed: u32, levels: Levels, end: End) -> Result<Run, String> {
    let mut commands: Vec<_> = (0..4).map(|port| format!("set hw port[{port}] {:#04x}", levels[port])).collect();
    match end {
        End::Before { address, limit } => {
            commands.extend([format!("break {address:#06x}"), format!("step {limit} clk")]);
        }
        End::Clock(0) => {}
        End::Clock(clock) => commands.push(format!("step {clock} clk")),
    }
    let run = simulate(Some(file), seed, &commands)?;
    let reached = match end {
        End::Before { address, .. } => run.end.pc == address,
        End::Clock(clock) => run.end.clock >= clock,
    };
    if reached { Ok(run) } else { Err(format!("s51 does not reach {end:x?} but {:?}", run.end)) }
}

/// Starts `s51`, gives it `commands` and reads its state.
fn simulate(file: Option<&File>, seed: u32, commands: &[String]) -> Result<Run, String> {
    // ucsim fills RAM with even numbers only if the seed is even.
    let seed = 2 * (seed % SEEDS) + 1;
    let sent = File::new("out", "");
    let mut child = Command::new("s51")
        .args(["-q", "-t", CPU, "-R", &seed.to_string()])
        .args(["-S", &format!("uart=0,in=/dev/null,out={}", sent.0.display())])
        .args(file.map(|file| &file.0))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("s51: {error}"))?;
    let state = ["state", "dump /i iram 0 0xff", "dump /i sfr 0x80 0xff", "dump /i xram 0 0xffff"].map(String::from);
    // ucsim shows the levels of the pins, which are those of the latch once nothing outside pulls them low.
    let latches = (0..4)
        .flat_map(|port| [format!("set hw port[{port}] 0xff"), format!("dump /i sfr {0:#04x} {0:#04x}", PORTS[port])]);
    let lines: String = commands.iter().cloned().chain(state).chain(latches).map(|command| command + "\n").collect();
    child
        .stdin
        .take()
        .expect("it is piped")
        .write_all((lines + "quit\n").as_bytes())
        .map_err(|error| format!("s51: {error}"))?;
    let output = child.wait_with_output().map_err(|error| format!("s51: {error}"))?;
    let text = String::from_utf8_lossy(&output.stdout);
    let sent = fs::read(&sent.0).map_err(|error| format!("s51: {error}"))?;
    parse(&text, sent).ok_or_else(|| {
        let lines: Vec<_> = text.lines().filter(|line| data_record(line).is_none()).collect();
        let errors = String::from_utf8_lossy(&output.stderr);
        format!("s51 does not print its state ({}):\n{}\n{errors}", output.status, lines.join("\n"))
    })
}

/// The program from `start` to `end` with the names of the instructions.
pub fn disassemble(file: &File, start: u16, end: u16) -> Result<String, String> {
    let list = format!("dc {start:#06x} {end:#06x}");
    let mut command = Command::new("s51");
    command.args(["-q", "-t", CPU, "-e", &list, "-e", "quit"]).arg(&file.0).stdin(Stdio::null());
    let output = command.output().map_err(|error| format!("s51: {error}"))?;
    let text = String::from_utf8_lossy(&output.stdout);
    Ok(text.lines().filter(|line| line.contains("0x")).collect::<Vec<_>>().join("\n"))
}

/// Reads what the commands of [`simulate`] print. `None` if anything is missing.
fn parse(text: &str, sent: Vec<u8>) -> Option<Run> {
    let line = |start| text.lines().find(|line| line.contains(start));
    let pc = u16::from_str_radix(between(line("CPU state= ")?, "PC= 0x", " ")?, 16).ok()?;
    let clock = between(line("Total time since last reset=")?, "(", " clks)")?.parse().ok()?;
    let mut lines = text.lines();
    let iram = *memory(&mut lines, 0)?;
    let mut sfr = sfr::Registers::default();
    for (address, value) in (0x80..=0xff).zip(*memory::<0x80>(&mut lines, 0x80)?) {
        sfr[address] = value;
    }
    // It follows ACC only after the next write to ACC in ucsim: see `known.rs`.
    sfr[PSW] = sfr[PSW] & !1 | sfr[ACC].count_ones() as u8 & 1;
    let xdata = memory(&mut lines, 0)?;
    let mut latches = [0; 4];
    for (latch, port) in latches.iter_mut().zip(PORTS) {
        *latch = memory::<1>(&mut lines, port.into())?[0];
    }
    let here = format!("{pc:#06x} ");
    let next = text.lines().find(|line| line.starts_with(&here)).unwrap_or("").trim().to_string();
    Some(Run { end: State { pc, clock, sfr, latches, iram, xdata }, next, sent })
}

fn between<'a>(text: &'a str, before: &str, after: &str) -> Option<&'a str> {
    text.split_once(before)?.1.split_once(after).map(|(found, _)| found)
}

/// The next dump in the format of Intel HEX. `None` if it does not cover the `N` bytes from `start` on exactly.
fn memory<const N: usize>(lines: &mut std::str::Lines, start: usize) -> Option<Box<[u8; N]>> {
    let mut bytes = Vec::with_capacity(N);
    for record in lines.filter_map(data_record) {
        match record {
            (_, data) if data.is_empty() => return bytes.into_boxed_slice().try_into().ok(),
            (address, _) if address != start + bytes.len() => return None,
            (_, data) => bytes.extend(data),
        }
    }
    None
}

/// The address and the data of a line of Intel HEX. The last record has no data. ucsim may print the echo of a command
/// in front of it.
fn data_record(line: &str) -> Option<(usize, Vec<u8>)> {
    let digits = line.split_once(':')?.1.trim_end().as_bytes();
    let bytes: Vec<u8> = digits
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect::<Option<_>>()?;
    let sum = bytes.iter().fold(0u8, |sum, byte| sum.wrapping_add(*byte));
    match &bytes[..] {
        [count, high, low, _, data @ .., _] if usize::from(*count) == data.len() && sum == 0 => {
            Some((usize::from(*high) << 8 | usize::from(*low), data.to_vec()))
        }
        _ => None,
    }
}

/// The image in the format of Intel HEX.
fn hex(image: &Image) -> String {
    let mut text = String::new();
    for (address, bytes) in image.segments() {
        for (row, data) in bytes.chunks(32).enumerate() {
            let place = u16::try_from(address + row * 32).expect("ucsim has 64 KiB of program memory");
            let [high, low] = place.to_be_bytes();
            let mut record = vec![data.len() as u8, high, low, 0];
            record.extend(data);
            let sum = record.iter().fold(0u8, |sum, byte| sum.wrapping_add(*byte));
            record.push(sum.wrapping_neg());
            text.push(':');
            text.extend(record.iter().map(|byte| format!("{byte:02X}")));
            text.push('\n');
        }
    }
    text + ":00000001FF\n"
}
