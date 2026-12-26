//! What a program can see of a machine.

use std::fmt;

use mcs51_emu::{Device, Machine, sfr};

/// Everything that a comparison looks at, taken between two instructions.
#[derive(Clone, PartialEq, Eq)]
pub struct State {
    pub pc: u16,
    /// Clocks of the oscillator since the reset.
    pub clock: u64,
    pub sfr: sfr::Registers,
    /// What the program put out last on each port. The registers have the levels of the pins.
    pub latches: [u8; 4],
    pub iram: [u8; 0x100],
    pub xdata: Box<[u8; 0x1_0000]>,
}

pub const PORTS: [u8; 4] = [sfr::P0, sfr::P1, sfr::P2, sfr::P3];

const NAMES: [(u8, &str); 26] = [
    (sfr::ACC, "ACC"),
    (sfr::B, "B"),
    (sfr::PSW, "PSW"),
    (sfr::SP, "SP"),
    (sfr::DPL, "DPL"),
    (sfr::DPH, "DPH"),
    (sfr::P0, "P0"),
    (sfr::P1, "P1"),
    (sfr::P2, "P2"),
    (sfr::P3, "P3"),
    (sfr::IE, "IE"),
    (sfr::IP, "IP"),
    (sfr::PCON, "PCON"),
    (sfr::TCON, "TCON"),
    (sfr::TMOD, "TMOD"),
    (sfr::TL0, "TL0"),
    (sfr::TH0, "TH0"),
    (sfr::TL1, "TL1"),
    (sfr::TH1, "TH1"),
    (sfr::SCON, "SCON"),
    (sfr::SBUF, "SBUF"),
    (sfr::T2CON, "T2CON"),
    (sfr::RCAP2L, "RCAP2L"),
    (sfr::RCAP2H, "RCAP2H"),
    (sfr::TL2, "TL2"),
    (sfr::TH2, "TH2"),
];

impl State {
    /// The registers that belong to a device are read from it, the way `mov` would. A port shows its pins.
    pub fn of<D: Device>(machine: &mut Machine<D>) -> State {
        let Machine { bus, device, pc, .. } = machine;
        let mut registers = bus.sfr.clone();
        for address in 0x80..=0xff {
            let processor = [sfr::ACC, sfr::B, sfr::PSW, sfr::SP, sfr::DPL, sfr::DPH].contains(&address);
            if let Some(value) = (!processor).then(|| device.read_sfr(address, false, bus)).flatten() {
                registers[address] = value;
            }
        }
        let latches = PORTS.map(|port| bus.pins.latch(port));
        State { pc: *pc, clock: bus.clock, sfr: registers, latches, iram: bus.iram, xdata: bus.xdata.clone() }
    }

    /// The places where two states differ: a name, the value here and the value in `other`.
    pub fn differences(&self, other: &State) -> Vec<(String, u64, u64)> {
        let mut found = Vec::new();
        let mut compare = |name: &dyn Fn() -> String, a: u64, b: u64| {
            if a != b {
                found.push((name(), a, b));
            }
        };
        compare(&|| "PC".into(), self.pc.into(), other.pc.into());
        compare(&|| "clock".into(), self.clock, other.clock);
        for address in 0x80..=0xff {
            compare(&|| register(address), self.sfr[address].into(), other.sfr[address].into());
        }
        for (port, (a, b)) in PORTS.into_iter().zip(self.latches.iter().zip(&other.latches)) {
            compare(&|| format!("latch of {}", register(port)), (*a).into(), (*b).into());
        }
        for (address, (a, b)) in self.iram.iter().zip(&other.iram).enumerate() {
            compare(&|| format!("iram[{address:#04x}]"), (*a).into(), (*b).into());
        }
        for (address, (a, b)) in self.xdata.iter().zip(&*other.xdata).enumerate() {
            compare(&|| format!("xdata[{address:#06x}]"), (*a).into(), (*b).into());
        }
        found
    }
}

/// XDATA is left out: it fills the screen and `differences` names the bytes that matter.
impl fmt::Debug for State {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let State { pc, clock, sfr, latches, iram, .. } = self;
        write!(f, "PC={pc:#06x} clock={clock}")?;
        for (address, name) in NAMES {
            write!(f, " {name}={:02x}", sfr[address])?;
        }
        write!(f, " latches={latches:02x?}")?;
        for (row, bytes) in iram.chunks(32).enumerate() {
            write!(f, "\n    iram[{:#04x}] {bytes:02x?}", row * 32)?;
        }
        Ok(())
    }
}

fn register(address: u8) -> String {
    let name = NAMES.iter().find(|(known, _)| *known == address);
    name.map_or_else(|| format!("sfr[{address:#04x}]"), |(_, name)| name.to_string())
}
