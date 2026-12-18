//! Runs an image in ucsim until its harness calls `halt()` (t51/include/t51.h).
//!
//! `s51 -t 8052 -I if=xram[T51_SIMIF] <image>.ihx`, stdin:
//!   set memory xram ADDR B0 B1 ...   (one per poke)
//!   run                              ("Program stopped itself" on halt())
//!   dump /i xram 0x7c00 0x7fff       (Intel HEX records)
//!   quit

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// A t51 trap (`sjmp .`) or a hang never stops ucsim.
const TIMEOUT: Duration = Duration::from_secs(30);
pub const WINDOW: u16 = 0x7C00;
const WINDOW_LEN: usize = 0x400;

/// XDATA 0x7C00..0x8000 after the image stopped itself.
pub struct Xram(Box<[u8; WINDOW_LEN]>);

impl Xram {
    pub fn read(&self, addr: u16, len: usize) -> &[u8] {
        let start = usize::from(addr - WINDOW);
        &self.0[start..start + len]
    }
}

/// Writes each `(addr, bytes)` of `poke` into XDATA, then runs `image` to its `halt()`.
/// Panics if s51 cannot run, the image does not stop itself within TIMEOUT, or the dump is
/// malformed.
pub fn run(image: &Path, poke: &[(u16, &[u8])]) -> Xram {
    static RUN: AtomicU32 = AtomicU32::new(0);
    // ucsim picks the loader by file extension and loads nothing for an unknown one.
    let ihx = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "sim-{}-{}.ihx",
        std::process::id(),
        RUN.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::copy(image, &ihx).unwrap_or_else(|e| panic!("{}: {e}", image.display()));

    let mut cmds = String::new();
    for (addr, bytes) in poke {
        cmds += &format!("set memory xram {addr:#06x}");
        for b in *bytes {
            cmds += &format!(" {b:#04x}");
        }
        cmds += "\n";
    }
    cmds += &format!("run\ndump /i xram {WINDOW:#06x} {:#06x}\nquit\n", usize::from(WINDOW) + WINDOW_LEN - 1);

    let mut child = Command::new("s51")
        .args(["-t", "8052", "-I"])
        .arg(format!("if=xram[{}]", simif()))
        .arg(&ihx)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("cannot run s51 (SDCC's ucsim_51; put an s51 symlink on PATH): {e}"));
    child.stdin.take().unwrap().write_all(cmds.as_bytes()).unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let out = std::thread::spawn(move || {
        let mut s = String::new();
        stdout.read_to_string(&mut s).map(|_| s)
    });
    let err = std::thread::spawn(move || {
        let mut s = String::new();
        stderr.read_to_string(&mut s).map(|_| s)
    });
    let deadline = Instant::now() + TIMEOUT;
    while child.try_wait().unwrap().is_none() {
        if Instant::now() > deadline {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("{}: did not stop within {TIMEOUT:?} (t51 trap or hang)", image.display());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let text = out.join().unwrap().unwrap() + &err.join().unwrap().unwrap();
    std::fs::remove_file(&ihx).unwrap();
    assert!(text.contains("Program stopped itself"), "{}: did not reach halt():\n{text}", image.display());
    parse_ihex(&text).unwrap_or_else(|e| panic!("{}: {e}:\n{text}", image.display()))
}

/// `0xFFFF` from the `#define T51_SIMIF` line, so the harness and the runner cannot disagree.
fn simif() -> &'static str {
    const T51_H: &str = include_str!("../../include/t51.h");
    T51_H
        .lines()
        .find_map(|l| l.strip_prefix("#define T51_SIMIF "))
        .expect("t51.h defines T51_SIMIF")
        .trim()
}

/// The `:`-lines of the output (echo and status lines are not); checksums verified.
fn parse_ihex(text: &str) -> Result<Xram, String> {
    let mut xram = Xram(Box::new([0; WINDOW_LEN]));
    let mut covered = 0;
    for line in text.lines().filter_map(|l| l.trim_end().strip_prefix(':')) {
        let bytes = (0..line.len())
            .step_by(2)
            .map(|i| line.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok()))
            .collect::<Option<Vec<u8>>>()
            .ok_or_else(|| format!("bad record :{line}"))?;
        if bytes.len() < 5 || bytes.len() != 5 + usize::from(bytes[0]) {
            return Err(format!("bad record length :{line}"));
        }
        if bytes.iter().fold(0u8, |s, b| s.wrapping_add(*b)) != 0 {
            return Err(format!("bad checksum :{line}"));
        }
        let addr = u16::from_be_bytes([bytes[1], bytes[2]]);
        let data = &bytes[4..bytes.len() - 1];
        match bytes[3] {
            0x00 => {
                let start = addr.checked_sub(WINDOW).map(usize::from).filter(|s| s + data.len() <= WINDOW_LEN);
                let start = start.ok_or_else(|| format!("record outside the window :{line}"))?;
                xram.0[start..start + data.len()].copy_from_slice(data);
                covered += data.len();
            }
            0x01 if covered == WINDOW_LEN => return Ok(xram),
            0x01 => return Err(format!("dump covered {covered} of {WINDOW_LEN} bytes")),
            t => return Err(format!("unexpected record type {t}")),
        }
    }
    Err("no end-of-file record".into())
}
