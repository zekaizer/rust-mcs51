use std::time::Duration;

use Place::*;

use crate::sfr::{self, ACC, B as REGISTER_B, DPH, DPL, IE, IP, PCON, PSW, SP};
use crate::{Bus, Config, Device, Fault, Image, Machine, Ranges};

/// Where the programs of these tests begin.
const START: u16 = 0x0123;

/// A place that an instruction can change.
#[derive(Clone, Copy, Debug)]
enum Place {
    A,
    B,
    /// All of PSW but the parity, which the tests compute, and the register bank, which they vary.
    Psw,
    Sp,
    Dptr,
    Pc,
    R(u8),
    Ram(u8),
    Sfr(u8),
    X(u16),
}

type Values = Vec<(Place, u16)>;

#[derive(Clone, PartialEq)]
struct State {
    pc: u16,
    sfr: sfr::Registers,
    iram: [u8; 0x100],
    xdata: Vec<u8>,
}

impl State {
    fn of<D>(machine: &Machine<D>) -> State {
        let Bus { sfr, iram, xdata, .. } = &machine.bus;
        State { pc: machine.pc, sfr: sfr.clone(), iram: *iram, xdata: xdata.to_vec() }
    }

    fn put(&mut self, values: &Values) {
        for (place, value) in values {
            let byte = *value as u8;
            let bank = self.sfr[PSW] & 0x18;
            match *place {
                A => self.sfr[ACC] = byte,
                B => self.sfr[REGISTER_B] = byte,
                Psw => self.sfr[PSW] = byte | bank,
                Sp => self.sfr[SP] = byte,
                Dptr => (self.sfr[DPL], self.sfr[DPH]) = (byte, (value >> 8) as u8),
                Pc => self.pc = *value,
                R(number) => self.iram[usize::from(bank + number)] = byte,
                Ram(address) => self.iram[usize::from(address)] = byte,
                Sfr(address) => self.sfr[address] = byte,
                X(address) => self.xdata[usize::from(address)] = byte,
            }
        }
        let ones = (0..8).filter(|bit| self.sfr[ACC] >> bit & 1 == 1).count();
        self.sfr[PSW] = self.sfr[PSW] & 0xfe | (ones % 2) as u8;
    }

    fn differences(&self, other: &State) -> Vec<String> {
        let mut found = Vec::new();
        if self.pc != other.pc {
            found.push(format!("pc {:#06x} {:#06x}", self.pc, other.pc));
        }
        let mut compare = |name, base: usize, left: &[u8], right: &[u8]| {
            for (index, (left, right)) in left.iter().zip(right).enumerate().filter(|(_, (left, right))| left != right)
            {
                found.push(format!("{name} {:#x}: {left:#04x} {right:#04x}", base + index));
            }
        };
        let bytes = |sfr: &sfr::Registers| (0x80..=0xff).map(|address| sfr[address]).collect::<Vec<_>>();
        compare("sfr", 0x80, &bytes(&self.sfr), &bytes(&other.sfr));
        compare("iram", 0, &self.iram, &other.iram);
        compare("xdata", 0, &self.xdata, &other.xdata);
        found
    }
}

fn machine_with<D: Device>(device: D, code: &[u8]) -> Machine<D> {
    let mut machine = Machine::new(Config::default(), device);
    machine.load(&Image::from_binary(START.into(), code));
    machine.pc = START;
    machine
}

fn put<D>(machine: &mut Machine<D>, values: &Values) {
    let mut state = State::of(machine);
    state.put(values);
    machine.pc = state.pc;
    machine.bus.sfr = state.sfr;
    machine.bus.iram = state.iram;
    machine.bus.xdata.copy_from_slice(&state.xdata);
}

/// One instruction, what matters of the state before it, and everything that it changes. PC moves to the next instruction
/// if `after` does not name it.
struct Case {
    code: Vec<u8>,
    before: Values,
    after: Values,
}

fn case(code: &[u8], before: &[(Place, u16)], after: &[(Place, u16)]) -> Case {
    Case { code: code.to_vec(), before: before.to_vec(), after: after.to_vec() }
}

const CY: u16 = 0x80;
const AC: u16 = 0x40;
const OV: u16 = 0x04;

/// Every instruction. Most of the values are those of the examples in Intel's description of the instruction set.
fn cases() -> Vec<Case> {
    let mut cases = vec![
        case(&[0x00], &[], &[]),
        // Arithmetic
        case(&[0x04], &[(A, 0xff)], &[(A, 0x00)]),
        case(&[0x05, 0x7f], &[(Ram(0x7f), 0x40)], &[(Ram(0x7f), 0x41)]),
        case(&[0x06], &[(R(0), 0x7e), (Ram(0x7e), 0xff)], &[(Ram(0x7e), 0x00)]),
        case(&[0x07], &[(R(1), 0xfe), (Ram(0xfe), 0x40)], &[(Ram(0xfe), 0x41)]),
        case(&[0x14], &[(A, 0x00)], &[(A, 0xff)]),
        case(&[0x15, 0x7f], &[(Ram(0x7f), 0x40)], &[(Ram(0x7f), 0x3f)]),
        case(&[0x16], &[(R(0), 0x7e), (Ram(0x7e), 0x00)], &[(Ram(0x7e), 0xff)]),
        case(&[0x17], &[(R(1), 0xfe), (Ram(0xfe), 0x40)], &[(Ram(0xfe), 0x3f)]),
        case(&[0xa3], &[(Dptr, 0x12ff)], &[(Dptr, 0x1300)]),
        case(&[0xa3], &[(Dptr, 0xffff)], &[(Dptr, 0x0000)]),
        case(&[0x24, 0xaa], &[(A, 0xc3), (Psw, AC)], &[(A, 0x6d), (Psw, CY | OV)]),
        case(&[0x25, 0x30], &[(A, 0xc3), (Ram(0x30), 0xaa), (Psw, CY)], &[(A, 0x6d), (Psw, CY | OV)]),
        case(&[0x26], &[(A, 0xc3), (R(0), 0x90), (Ram(0x90), 0xaa), (Psw, 0)], &[(A, 0x6d), (Psw, CY | OV)]),
        case(&[0x27], &[(A, 0xc3), (R(1), 0x30), (Ram(0x30), 0xaa), (Psw, 0)], &[(A, 0x6d), (Psw, CY | OV)]),
        case(&[0x34, 0xaa], &[(A, 0xc3), (Psw, CY)], &[(A, 0x6e), (Psw, CY | OV)]),
        case(&[0x35, 0x30], &[(A, 0xc3), (Ram(0x30), 0xaa), (Psw, CY)], &[(A, 0x6e), (Psw, CY | OV)]),
        case(&[0x36], &[(A, 0xc3), (R(0), 0x90), (Ram(0x90), 0xaa), (Psw, CY)], &[(A, 0x6e), (Psw, CY | OV)]),
        case(&[0x37], &[(A, 0xc3), (R(1), 0x30), (Ram(0x30), 0xaa), (Psw, 0)], &[(A, 0x6d), (Psw, CY | OV)]),
        case(&[0x94, 0x54], &[(A, 0xc9), (Psw, CY | AC)], &[(A, 0x74), (Psw, OV)]),
        case(&[0x95, 0x30], &[(A, 0xc9), (Ram(0x30), 0x54), (Psw, CY)], &[(A, 0x74), (Psw, OV)]),
        case(&[0x96], &[(A, 0xc9), (R(0), 0x90), (Ram(0x90), 0x54), (Psw, CY)], &[(A, 0x74), (Psw, OV)]),
        case(&[0x97], &[(A, 0xc9), (R(1), 0x30), (Ram(0x30), 0x54), (Psw, 0)], &[(A, 0x75), (Psw, OV)]),
        case(&[0xa4], &[(A, 80), (B, 160), (Psw, CY)], &[(A, 0x00), (B, 0x32), (Psw, OV)]),
        case(&[0x84], &[(A, 251), (B, 18), (Psw, CY | OV)], &[(A, 13), (B, 17), (Psw, 0)]),
        case(&[0xd4], &[(A, 0xbe), (Psw, 0)], &[(A, 0x24), (Psw, CY)]),
        // Logic
        case(&[0x42, 0x30], &[(A, 0xc3), (Ram(0x30), 0x55)], &[(Ram(0x30), 0xd7)]),
        case(&[0x43, 0x30, 0x32], &[(Ram(0x30), 0x41)], &[(Ram(0x30), 0x73)]),
        case(&[0x44, 0x55], &[(A, 0xc3)], &[(A, 0xd7)]),
        case(&[0x45, 0x30], &[(A, 0xc3), (Ram(0x30), 0x55)], &[(A, 0xd7)]),
        case(&[0x46], &[(A, 0xc3), (R(0), 0x90), (Ram(0x90), 0x55)], &[(A, 0xd7)]),
        case(&[0x47], &[(A, 0xc3), (R(1), 0x30), (Ram(0x30), 0x55)], &[(A, 0xd7)]),
        case(&[0x52, 0x30], &[(A, 0xc3), (Ram(0x30), 0x55)], &[(Ram(0x30), 0x41)]),
        case(&[0x53, 0x30, 0x73], &[(Ram(0x30), 0x3a)], &[(Ram(0x30), 0x32)]),
        case(&[0x54, 0x55], &[(A, 0xc3)], &[(A, 0x41)]),
        case(&[0x55, 0x30], &[(A, 0xc3), (Ram(0x30), 0x55)], &[(A, 0x41)]),
        case(&[0x56], &[(A, 0xc3), (R(0), 0x90), (Ram(0x90), 0x55)], &[(A, 0x41)]),
        case(&[0x57], &[(A, 0xc3), (R(1), 0x30), (Ram(0x30), 0x55)], &[(A, 0x41)]),
        case(&[0x62, 0x30], &[(A, 0xc3), (Ram(0x30), 0xaa)], &[(Ram(0x30), 0x69)]),
        case(&[0x63, 0x30, 0x31], &[(Ram(0x30), 0x32)], &[(Ram(0x30), 0x03)]),
        case(&[0x64, 0xaa], &[(A, 0xc3)], &[(A, 0x69)]),
        case(&[0x65, 0x30], &[(A, 0xc3), (Ram(0x30), 0xaa)], &[(A, 0x69)]),
        case(&[0x66], &[(A, 0xc3), (R(0), 0x90), (Ram(0x90), 0xaa)], &[(A, 0x69)]),
        case(&[0x67], &[(A, 0xc3), (R(1), 0x30), (Ram(0x30), 0xaa)], &[(A, 0x69)]),
        case(&[0xe4], &[(A, 0x5c)], &[(A, 0x00)]),
        case(&[0xf4], &[(A, 0x5c)], &[(A, 0xa3)]),
        case(&[0x03], &[(A, 0xc5)], &[(A, 0xe2)]),
        case(&[0x23], &[(A, 0xc5)], &[(A, 0x8b)]),
        case(&[0x13], &[(A, 0xc5), (Psw, AC | OV)], &[(A, 0x62), (Psw, CY | AC | OV)]),
        case(&[0x13], &[(A, 0x02), (Psw, CY)], &[(A, 0x81), (Psw, 0)]),
        case(&[0x33], &[(A, 0xc5), (Psw, AC | OV)], &[(A, 0x8a), (Psw, CY | AC | OV)]),
        case(&[0x33], &[(A, 0x40), (Psw, CY)], &[(A, 0x81), (Psw, 0)]),
        case(&[0xc4], &[(A, 0xc5)], &[(A, 0x5c)]),
        // Bits
        case(&[0xc3], &[(Psw, CY | AC | OV)], &[(Psw, AC | OV)]),
        case(&[0xd3], &[(Psw, 0)], &[(Psw, CY)]),
        case(&[0xb3], &[(Psw, CY | AC)], &[(Psw, AC)]),
        case(&[0xb3], &[(Psw, OV)], &[(Psw, CY | OV)]),
        case(&[0xc2, 0x00], &[(Ram(0x20), 0xff)], &[(Ram(0x20), 0xfe)]),
        case(&[0xc2, 0x7f], &[(Ram(0x2f), 0xff)], &[(Ram(0x2f), 0x7f)]),
        case(&[0xc2, 0x92], &[(Sfr(0x90), 0x5d)], &[(Sfr(0x90), 0x59)]),
        case(&[0xd2, 0x09], &[(Ram(0x21), 0x00)], &[(Ram(0x21), 0x02)]),
        case(&[0xd2, 0x90], &[(Sfr(0x90), 0x34)], &[(Sfr(0x90), 0x35)]),
        case(&[0xd2, 0xe7], &[(A, 0x01)], &[(A, 0x81)]),
        case(&[0xb2, 0x91], &[(Sfr(0x90), 0x5b)], &[(Sfr(0x90), 0x59)]),
        case(&[0xb2, 0x2b], &[(Ram(0x25), 0x00)], &[(Ram(0x25), 0x08)]),
        case(&[0x92, 0x93], &[(Sfr(0x90), 0x35), (Psw, CY)], &[(Sfr(0x90), 0x3d)]),
        case(&[0x92, 0x44], &[(Ram(0x28), 0xff), (Psw, 0)], &[(Ram(0x28), 0xef)]),
        case(&[0xa2, 0xb3], &[(Sfr(0xb0), 0xc5), (Psw, CY)], &[(Psw, 0)]),
        case(&[0xa2, 0x0f], &[(Ram(0x21), 0x80), (Psw, 0)], &[(Psw, CY)]),
        case(&[0x72, 0xe0], &[(A, 0x01), (Psw, 0)], &[(Psw, CY)]),
        case(&[0x72, 0xe0], &[(A, 0xfe), (Psw, CY)], &[]),
        case(&[0x72, 0xe0], &[(A, 0xfe), (Psw, 0)], &[]),
        case(&[0xa0, 0xe0], &[(A, 0xfe), (Psw, 0)], &[(Psw, CY)]),
        case(&[0xa0, 0xe0], &[(A, 0x01), (Psw, 0)], &[]),
        case(&[0x82, 0xe7], &[(A, 0x80), (Psw, CY)], &[]),
        case(&[0x82, 0xe7], &[(A, 0x7f), (Psw, CY)], &[(Psw, 0)]),
        case(&[0x82, 0xe7], &[(A, 0x80), (Psw, 0)], &[]),
        case(&[0xb0, 0xe7], &[(A, 0x80), (Psw, CY)], &[(Psw, 0)]),
        case(&[0xb0, 0xe7], &[(A, 0x7f), (Psw, CY)], &[]),
        // Moves
        case(&[0x74, 0x5a], &[], &[(A, 0x5a)]),
        case(&[0x75, 0x30, 0x5a], &[], &[(Ram(0x30), 0x5a)]),
        case(&[0x75, 0x90, 0x5a], &[], &[(Sfr(0x90), 0x5a)]),
        case(&[0x76, 0x5a], &[(R(0), 0x90)], &[(Ram(0x90), 0x5a)]),
        case(&[0x77, 0x5a], &[(R(1), 0x30)], &[(Ram(0x30), 0x5a)]),
        case(&[0x85, 0x30, 0x31], &[(Ram(0x30), 0x5a)], &[(Ram(0x31), 0x5a)]),
        case(&[0x86, 0x31], &[(R(0), 0x90), (Ram(0x90), 0x5a)], &[(Ram(0x31), 0x5a)]),
        case(&[0x87, 0x90], &[(R(1), 0x30), (Ram(0x30), 0x5a)], &[(Sfr(0x90), 0x5a)]),
        case(&[0xa6, 0x31], &[(R(0), 0x90), (Ram(0x31), 0x5a)], &[(Ram(0x90), 0x5a)]),
        case(&[0xa7, 0x90], &[(R(1), 0x30), (Sfr(0x90), 0x5a)], &[(Ram(0x30), 0x5a)]),
        case(&[0xe5, 0x30], &[(Ram(0x30), 0x5a)], &[(A, 0x5a)]),
        case(&[0xe6], &[(R(0), 0x90), (Ram(0x90), 0x5a)], &[(A, 0x5a)]),
        case(&[0xe7], &[(R(1), 0x30), (Ram(0x30), 0x5a)], &[(A, 0x5a)]),
        case(&[0xf5, 0x30], &[(A, 0x5a)], &[(Ram(0x30), 0x5a)]),
        case(&[0xf5, 0xf0], &[(A, 0x5a)], &[(B, 0x5a)]),
        case(&[0xf6], &[(A, 0x5a), (R(0), 0x90)], &[(Ram(0x90), 0x5a)]),
        case(&[0xf7], &[(A, 0x5a), (R(1), 0x30)], &[(Ram(0x30), 0x5a)]),
        case(&[0x90, 0x12, 0x34], &[], &[(Dptr, 0x1234)]),
        case(&[0x83, 0x11, 0x22, 0x33], &[(A, 2)], &[(A, 0x33), (Pc, START + 1)]),
        case(&[0x93, 0x11, 0x22, 0x33], &[(A, 0xff), (Dptr, START - 0xfd)], &[(A, 0x22), (Pc, START + 1)]),
        case(&[0xe0], &[(Dptr, 0x1234), (X(0x1234), 0x5a)], &[(A, 0x5a)]),
        case(&[0xe2], &[(Sfr(0xa0), 0x12), (R(0), 0x34), (X(0x1234), 0x5a)], &[(A, 0x5a)]),
        case(&[0xe3], &[(Sfr(0xa0), 0xff), (R(1), 0xff), (X(0xffff), 0x5a)], &[(A, 0x5a)]),
        case(&[0xf0], &[(A, 0x5a), (Dptr, 0x1234)], &[(X(0x1234), 0x5a)]),
        case(&[0xf2], &[(A, 0x5a), (Sfr(0xa0), 0x12), (R(0), 0x34)], &[(X(0x1234), 0x5a)]),
        case(&[0xf3], &[(A, 0x5a), (Sfr(0xa0), 0x00), (R(1), 0x00)], &[(X(0x0000), 0x5a)]),
        case(&[0xc0, 0x83], &[(Sp, 0x39), (Dptr, 0x0123)], &[(Sp, 0x3a), (Ram(0x3a), 0x01)]),
        // The stack pointer moves before the read of a push and before the write of a pop.
        case(&[0xc0, 0x81], &[(Sp, 0x39)], &[(Sp, 0x3a), (Ram(0x3a), 0x3a)]),
        case(&[0xd0, 0x82], &[(Sp, 0x32), (Ram(0x32), 0x01), (Dptr, 0)], &[(Sp, 0x31), (Dptr, 1)]),
        case(&[0xd0, 0x81], &[(Sp, 0x30), (Ram(0x30), 0x20)], &[(Sp, 0x20)]),
        case(&[0xc5, 0x30], &[(A, 0x3f), (Ram(0x30), 0x75)], &[(A, 0x75), (Ram(0x30), 0x3f)]),
        case(&[0xc6], &[(A, 0x3f), (R(0), 0x90), (Ram(0x90), 0x75)], &[(A, 0x75), (Ram(0x90), 0x3f)]),
        case(&[0xc7], &[(A, 0x3f), (R(1), 0x20), (Ram(0x20), 0x75)], &[(A, 0x75), (Ram(0x20), 0x3f)]),
        case(&[0xd6], &[(A, 0x36), (R(0), 0x90), (Ram(0x90), 0x75)], &[(A, 0x35), (Ram(0x90), 0x76)]),
        case(&[0xd7], &[(A, 0x36), (R(1), 0x20), (Ram(0x20), 0x75)], &[(A, 0x35), (Ram(0x20), 0x76)]),
        // Jumps
        case(&[0x80, 0x7f], &[], &[(Pc, START + 2 + 127)]),
        case(&[0x80, 0x80], &[], &[(Pc, START + 2 - 128)]),
        case(&[0x40, 0x10], &[(Psw, CY)], &[(Pc, START + 0x12)]),
        case(&[0x40, 0x10], &[(Psw, 0)], &[]),
        case(&[0x50, 0x10], &[(Psw, 0)], &[(Pc, START + 0x12)]),
        case(&[0x50, 0x10], &[(Psw, CY)], &[]),
        case(&[0x60, 0x10], &[(A, 0)], &[(Pc, START + 0x12)]),
        case(&[0x60, 0x10], &[(A, 0x80)], &[]),
        case(&[0x70, 0x10], &[(A, 0x80)], &[(Pc, START + 0x12)]),
        case(&[0x70, 0x10], &[(A, 0)], &[]),
        case(&[0x10, 0xe3, 0x10], &[(A, 0x56)], &[]),
        case(&[0x10, 0xe2, 0x10], &[(A, 0x56)], &[(A, 0x52), (Pc, START + 0x13)]),
        case(&[0x20, 0x08, 0x10], &[(Ram(0x21), 0x01)], &[(Pc, START + 0x13)]),
        case(&[0x20, 0x08, 0x10], &[(Ram(0x21), 0xfe)], &[]),
        case(&[0x30, 0xe3, 0x10], &[(A, 0x56)], &[(Pc, START + 0x13)]),
        case(&[0x30, 0xe2, 0x10], &[(A, 0x56)], &[]),
        case(&[0xb4, 0x60, 0x10], &[(A, 0x5f), (Psw, AC)], &[(Psw, CY | AC), (Pc, START + 0x13)]),
        case(&[0xb4, 0x60, 0x10], &[(A, 0x61), (Psw, CY)], &[(Psw, 0), (Pc, START + 0x13)]),
        case(&[0xb4, 0x60, 0x10], &[(A, 0x60), (Psw, CY)], &[(Psw, 0)]),
        case(&[0xb5, 0x30, 0x10], &[(A, 0x01), (Ram(0x30), 0xff), (Psw, 0)], &[(Psw, CY), (Pc, START + 0x13)]),
        case(&[0xb6, 0x10, 0x20], &[(R(0), 0x90), (Ram(0x90), 0x0f), (Psw, 0)], &[(Psw, CY), (Pc, START + 0x23)]),
        case(&[0xb7, 0x10, 0x20], &[(R(1), 0x30), (Ram(0x30), 0x10), (Psw, CY)], &[(Psw, 0)]),
        case(&[0xd5, 0x40, 0xfd], &[(Ram(0x40), 0x01)], &[(Ram(0x40), 0x00)]),
        case(&[0xd5, 0x40, 0xfd], &[(Ram(0x40), 0x00)], &[(Ram(0x40), 0xff), (Pc, START)]),
        case(&[0x73], &[(A, 0xff), (Dptr, 0x1201)], &[(Pc, 0x1300)]),
        case(&[0x73], &[(A, 0x02), (Dptr, 0xffff)], &[(Pc, 0x0001)]),
        case(&[0x02, 0x12, 0x34], &[], &[(Pc, 0x1234)]),
        case(&[0x12, 0x12, 0x34], &[(Sp, 0x37)], &[(Sp, 0x39), (Ram(0x38), 0x26), (Ram(0x39), 0x01), (Pc, 0x1234)]),
        case(&[0x22], &[(Sp, 0x3b), (Ram(0x3a), 0x23), (Ram(0x3b), 0x01)], &[(Sp, 0x39), (Pc, 0x0123)]),
        case(&[0x32], &[(Sp, 0x3b), (Ram(0x3a), 0x23), (Ram(0x3b), 0x01)], &[(Sp, 0x39), (Pc, 0x0123)]),
    ];
    for page in 0..8 {
        let target = page << 8 | 0x45;
        cases.push(case(&[(page as u8) << 5 | 0x01, 0x45], &[], &[(Pc, target)]));
        cases.push(case(
            &[(page as u8) << 5 | 0x11, 0x45],
            &[(Sp, 0x37)],
            &[(Sp, 0x39), (Ram(0x38), 0x25), (Ram(0x39), 0x01), (Pc, target)],
        ));
    }
    for n in 0..8 {
        let r = u16::from(n);
        cases.extend([
            case(&[0x08 | n], &[(R(n), 0xff)], &[(R(n), 0x00)]),
            case(&[0x18 | n], &[(R(n), 0x00)], &[(R(n), 0xff)]),
            case(&[0x28 | n], &[(A, 0xc3), (R(n), 0xaa), (Psw, AC)], &[(A, 0x6d), (Psw, CY | OV)]),
            case(&[0x38 | n], &[(A, 0xc3), (R(n), 0xaa), (Psw, CY)], &[(A, 0x6e), (Psw, CY | OV)]),
            case(&[0x48 | n], &[(A, 0xc3), (R(n), 0x55)], &[(A, 0xd7)]),
            case(&[0x58 | n], &[(A, 0xc3), (R(n), 0x55)], &[(A, 0x41)]),
            case(&[0x68 | n], &[(A, 0xc3), (R(n), 0xaa)], &[(A, 0x69)]),
            case(&[0x78 | n, 0x50 + n], &[], &[(R(n), 0x50 + r)]),
            case(&[0x88 | n, 0x30], &[(R(n), 0x50 + r)], &[(Ram(0x30), 0x50 + r)]),
            case(&[0x98 | n], &[(A, 0xc9), (R(n), 0x54), (Psw, CY)], &[(A, 0x74), (Psw, OV)]),
            case(&[0xa8 | n, 0x30], &[(Ram(0x30), 0x50 + r)], &[(R(n), 0x50 + r)]),
            case(&[0xb8 | n, 0x60, 0x10], &[(R(n), 0x5f), (Psw, 0)], &[(Psw, CY), (Pc, START + 0x13)]),
            case(&[0xc8 | n], &[(A, 0x3f), (R(n), 0x75)], &[(A, 0x75), (R(n), 0x3f)]),
            case(&[0xd8 | n, 0x10], &[(R(n), 0x00)], &[(R(n), 0xff), (Pc, START + 0x12)]),
            case(&[0xd8 | n, 0x10], &[(R(n), 0x01)], &[(R(n), 0x00)]),
            case(&[0xe8 | n], &[(R(n), 0x50 + r)], &[(A, 0x50 + r)]),
            case(&[0xf8 | n], &[(A, 0x50 + r)], &[(R(n), 0x50 + r)]),
        ]);
    }
    cases
}

#[test]
fn every_instruction_changes_what_the_manual_says_and_nothing_else() {
    let mut seen = [false; 256];
    for Case { code, before, after } in cases() {
        seen[usize::from(code[0])] = true;
        let mut machine = machine_with((), &code);
        // Flags that a case does not name have to stay, whatever they are.
        let names_flags = before.iter().any(|(place, _)| matches!(place, Psw));
        for flags in if names_flags { &[0][..] } else { &[0x00, 0xe6] } {
            for bank in 0..4 {
                machine.bus.sfr[PSW] = flags | bank << 3;
                machine.pc = START;
                put(&mut machine, &before);
                let mut expected = State::of(&machine);
                expected.pc += code.len() as u16;
                expected.put(&after);
                assert_eq!(machine.step(), Ok(()), "{code:02x?}");
                let differences = expected.differences(&State::of(&machine));
                assert!(differences.is_empty(), "{code:02x?} in bank {bank}, expected and found: {differences:?}");
            }
        }
    }
    let missing: Vec<_> = (0..=255u8).filter(|opcode| !seen[usize::from(*opcode)]).collect();
    assert_eq!(missing, [0xa5]);
}

/// Does `code`, one instruction, with all values of A, of the operand at 0x30 and of the carry. Calls `check` with the
/// three and with A and PSW after it.
fn for_all_operands(code: &[u8], check: impl Fn(i32, i32, i32, i32, u8)) {
    let mut machine = machine_with((), code);
    for (a, operand, carry) in (0..0x2_0000u32).map(|n| (n as u8, (n >> 8) as u8, (n >> 16) as u8)) {
        machine.pc = START;
        machine.bus.sfr[ACC] = a;
        machine.bus.sfr[PSW] = carry << 7;
        machine.bus.iram[0x30] = operand;
        machine.step().unwrap();
        check(a.into(), operand.into(), carry.into(), machine.bus.sfr[ACC].into(), machine.bus.sfr[PSW]);
    }
}

/// PSW with these flags and the parity of `a`.
fn psw(carry: bool, auxiliary: bool, overflow: bool, a: i32) -> u8 {
    u8::from(carry) << 7 | u8::from(auxiliary) << 6 | u8::from(overflow) << 2 | (a.count_ones() % 2) as u8
}

fn signed(byte: i32) -> i32 {
    if byte < 128 { byte } else { byte - 256 }
}

#[test]
fn sums_and_differences_have_the_flags_of_their_definition() {
    let overflows = |result: i32| !(-128..=127).contains(&result);
    let sum = |a, b, carry, result, flags| {
        let exact = a + b + carry;
        assert_eq!(result, exact % 256, "{a} + {b} + {carry}");
        let overflow = overflows(signed(a) + signed(b) + carry);
        assert_eq!(flags, psw(exact > 255, a % 16 + b % 16 + carry > 15, overflow, result), "{a} + {b} + {carry}");
    };
    for_all_operands(&[0x25, 0x30], |a, b, _, result, flags| sum(a, b, 0, result, flags));
    for_all_operands(&[0x35, 0x30], sum);
    for_all_operands(&[0x95, 0x30], |a, b, borrow, result, flags| {
        let exact = a - b - borrow;
        assert_eq!(result, exact.rem_euclid(256), "{a} - {b} - {borrow}");
        let overflow = overflows(signed(a) - signed(b) - borrow);
        assert_eq!(flags, psw(exact < 0, a % 16 - b % 16 - borrow < 0, overflow, result), "{a} - {b} - {borrow}");
    });
}

#[test]
fn products_and_quotients_are_exact() {
    let mut machine = machine_with((), &[0xa4, 0x84]);
    for (a, b) in (0..=0xffffu16).map(|n| (n as u8, (n >> 8) as u8)) {
        machine.pc = START;
        put(&mut machine, &vec![(Psw, CY)]);
        (machine.bus.sfr[ACC], machine.bus.sfr[REGISTER_B]) = (a, b);
        machine.step().unwrap();
        let (low, high, flags) = (machine.bus.sfr[ACC], machine.bus.sfr[REGISTER_B], machine.bus.sfr[PSW]);
        let product = u32::from(a) * u32::from(b);
        assert_eq!(u32::from(high) * 256 + u32::from(low), product, "{a} * {b}");
        assert_eq!(flags, psw(false, false, product > 255, low.into()), "{a} * {b}");

        put(&mut machine, &vec![(Psw, CY)]);
        (machine.bus.sfr[ACC], machine.bus.sfr[REGISTER_B]) = (a, b);
        machine.step().unwrap();
        let (quotient, remainder, flags) = (machine.bus.sfr[ACC], machine.bus.sfr[REGISTER_B], machine.bus.sfr[PSW]);
        assert_eq!(flags, psw(false, false, b == 0, quotient.into()), "{a} / {b}");
        if b != 0 {
            assert!(remainder < b, "{a} / {b}");
            assert_eq!(u32::from(quotient) * u32::from(b) + u32::from(remainder), a.into(), "{a} / {b}");
        }
    }
}

#[test]
fn da_corrects_every_sum_of_decimal_numbers() {
    let decimal = |n: u32| (n / 10 * 16 + n % 10) as u8;
    // addc a,0x30; da a
    let mut machine = machine_with((), &[0x35, 0x30, 0xd4]);
    for (left, right, carry) in (0..20_000).map(|n| (n % 100, n / 100 % 100, n / 10_000)) {
        machine.pc = START;
        (machine.bus.sfr[ACC], machine.bus.iram[0x30]) = (decimal(left), decimal(right));
        machine.bus.sfr[PSW] = (carry as u8) << 7;
        machine.step().unwrap();
        machine.step().unwrap();
        let sum = left + right + carry;
        let result = (machine.bus.sfr[ACC], machine.bus.sfr[PSW] & 0x80 != 0);
        assert_eq!(result, (decimal(sum % 100), sum > 99), "{left} + {right} + {carry}");
    }
}

/// The manual: `da` adds 0x00, 0x06, 0x60 or 0x66, and it can set the carry but not clear it. OV and AC stay.
#[test]
fn da_adds_one_of_four_numbers_to_any_a() {
    let mut machine = machine_with((), &[0xd4]);
    for (a, flags) in (0..0x100).flat_map(|a| (0..8).map(move |flags| (a, flags))) {
        let (carry, auxiliary, overflow) = (flags & 1 != 0, flags & 2 != 0, flags & 4 != 0);
        machine.pc = START;
        machine.bus.sfr[ACC] = a as u8;
        machine.bus.sfr[PSW] = psw(carry, auxiliary, overflow, 0);
        machine.step().unwrap();
        let high = carry || a > 0x99;
        let result = (a + if high { 0x60 } else { 0 } + if auxiliary || a % 16 > 9 { 6 } else { 0 }) % 256;
        let found = (i32::from(machine.bus.sfr[ACC]), machine.bus.sfr[PSW]);
        assert_eq!(found, (result, psw(high, auxiliary, overflow, result)), "{a:#x} with flags {flags:#b}");
    }
}

#[test]
fn addresses_of_code_wrap_around() {
    // sjmp at the end of memory, forwards; then backwards from the beginning.
    let mut machine = Machine::new(Config::default(), ());
    machine.load(&Image::from_binary(0xfffd, &[0x80, 0x02, 0x00]));
    machine.load(&Image::from_binary(0x0001, &[0x80, 0xfa]));
    machine.pc = 0xfffd;
    machine.step().unwrap();
    assert_eq!(machine.pc, 0x0001);
    machine.step().unwrap();
    assert_eq!(machine.pc, 0xfffd);
    // An instruction with its first byte at the end.
    machine.load(&Image::from_binary(0xffff, &[0x74]));
    machine.load(&Image::from_binary(0x0000, &[0x55]));
    machine.pc = 0xffff;
    machine.step().unwrap();
    assert_eq!((machine.pc, machine.bus.sfr[ACC]), (0x0001, 0x55));
    // ajmp takes its page from the next instruction, not from its own address.
    machine.load(&Image::from_binary(0x07fe, &[0x21, 0x34]));
    machine.pc = 0x07fe;
    machine.step().unwrap();
    assert_eq!(machine.pc, 0x0934);
}

#[test]
fn a_write_to_psw_selects_the_bank_and_cannot_set_the_parity() {
    // mov psw,#0x19; mov a,r0; mov psw,#0xff
    let mut machine = machine_with((), &[0x75, 0xd0, 0x19, 0xe8, 0x75, 0xd0, 0xff]);
    machine.bus.iram[0x18] = 0x03;
    machine.step().unwrap();
    assert_eq!(machine.bus.sfr[PSW], 0x18);
    machine.step().unwrap();
    machine.step().unwrap();
    assert_eq!((machine.bus.sfr[ACC], machine.bus.sfr[PSW]), (0x03, 0xfe));
}

/// Does one step that must end with `fault` and checks that it changed nothing but the time.
fn assert_fault<D: Device>(machine: &mut Machine<D>, fault: Fault) {
    let (state, stack_peak) = (State::of(machine), machine.stack_peak);
    assert_eq!(machine.step(), Err(fault.clone()));
    assert_eq!(state.differences(&State::of(machine)), Vec::<String>::new(), "after {fault:?}");
    assert_eq!(stack_peak, machine.stack_peak, "after {fault:?}");
}

#[test]
fn a_missing_byte_of_program_is_a_fault() {
    let pc = START;
    let end = |code: &[u8]| pc + code.len() as u16;
    assert_fault(&mut machine_with((), &[]), Fault::NoCode { pc, address: pc });
    // Each instruction of two or three bytes without its last one.
    let sizes = |case: &Case| if matches!(case.code[0], 0x83 | 0x93) { 1 } else { case.code.len() };
    for case in cases().iter().filter(|case| sizes(case) > 1) {
        let code = &case.code[..case.code.len() - 1];
        let mut machine = machine_with((), code);
        put(&mut machine, &case.before);
        assert_fault(&mut machine, Fault::NoCode { pc, address: end(code) });
    }
    // movc a,@a+pc and movc a,@a+dptr
    let mut machine = machine_with((), &[0x83]);
    machine.bus.sfr[ACC] = 0x10;
    assert_fault(&mut machine, Fault::NoCode { pc, address: pc + 0x11 });
    let mut machine = machine_with((), &[0x93]);
    put(&mut machine, &vec![(A, 0x10), (Dptr, 0xfff8)]);
    assert_fault(&mut machine, Fault::NoCode { pc, address: 0x0008 });
}

#[test]
fn the_opcode_a5_is_a_fault() {
    assert_fault(&mut machine_with((), &[0xa5]), Fault::UndefinedInstruction { pc: START });
}

#[test]
fn xdata_that_the_chip_does_not_have_is_a_fault() {
    for opcode in [0xe0, 0xe2, 0xe3, 0xf0, 0xf2, 0xf3] {
        let mut machine = machine_with((), &[opcode]);
        machine.config.xdata = [0..=0x11ff, 0x2000..=0x2fff].into();
        for address in [0x1200, 0x1fff, 0x3000] {
            put(&mut machine, &vec![(Dptr, address), (Sfr(0xa0), address >> 8), (R(0), address), (R(1), address)]);
            assert_fault(&mut machine, Fault::NoXdata { pc: START, address });
        }
        for address in [0x0000, 0x11ff, 0x2000, 0x2fff] {
            machine.pc = START;
            put(&mut machine, &vec![(Dptr, address), (Sfr(0xa0), address >> 8), (R(0), address), (R(1), address)]);
            assert_eq!(machine.step(), Ok(()), "{opcode:#x} at {address:#x}");
        }
    }
}

#[test]
fn ram_that_the_chip_does_not_have_is_a_fault() {
    let pc = START;
    let small = |code: &[u8], before: &[(Place, u16)]| {
        let mut machine = machine_with((), code);
        machine.config.iram_size = 128;
        put(&mut machine, &before.to_vec());
        machine
    };
    for case in cases().iter().filter(|case| case.code[0] & 0x0e == 6) {
        let mut machine = small(&case.code, &case.before);
        let register = usize::from(case.code[0] & 1);
        machine.bus.iram[register] = 0x80;
        assert_fault(&mut machine, Fault::NoIram { pc, address: 0x80 });
        machine.bus.iram[register] = 0x7f;
        assert_eq!(machine.step(), Ok(()));
    }
    for (code, sp, address) in [
        // push, lcall, acall
        (&[0xc0, 0x30][..], 0x7f, 0x80),
        (&[0x12, 0x00, 0x00], 0x7f, 0x80),
        (&[0x12, 0x00, 0x00], 0x7e, 0x80),
        (&[0x11, 0x00], 0x90, 0x91),
        // pop, ret, reti
        (&[0xd0, 0x30], 0x80, 0x80),
        (&[0x22], 0x81, 0x81),
        (&[0x32], 0x80, 0x80),
        (&[0x22], 0x00, 0xff),
    ] {
        assert_fault(&mut small(code, &[(Sp, sp)]), Fault::NoIram { pc, address });
    }
    // Direct addresses above 0x7f are registers, so these work on a chip with 128 bytes.
    for (code, sp) in [(&[0xc0, 0xe0][..], 0x7e), (&[0x12, 0x00, 0x00], 0x7d), (&[0xd0, 0xe0], 0x7f), (&[0x22], 0x7f)] {
        assert_eq!(small(code, &[(Sp, sp)]).step(), Ok(()), "{code:02x?}");
    }
    // The stack does not go around at the end of 256 bytes.
    for (code, sp) in [(&[0xc0, 0xe0][..], 0xff), (&[0x12, 0x00, 0x00], 0xff), (&[0x11, 0x00], 0xfe)] {
        let mut machine = machine_with((), code);
        put(&mut machine, &vec![(Sp, sp)]);
        assert_fault(&mut machine, Fault::NoIram { pc, address: 0x100 });
    }
}

/// Asks for the interrupts in `requests` and notes what happens.
#[derive(Default)]
struct Lines {
    requests: u32,
    entered: Vec<u8>,
    advances: Vec<(u32, u64)>,
}

impl Device for Lines {
    fn advance(&mut self, clocks: u32, bus: &mut Bus) {
        self.advances.push((clocks, bus.clock));
    }

    fn interrupts(&self, _: &Bus) -> u32 {
        self.requests
    }

    fn enter_interrupt(&mut self, number: u8, bus: &mut Bus) {
        self.entered.push(number);
        self.requests &= !(1 << number);
        assert_eq!(bus.sfr[PCON] & 3, 0, "PCON still says that the processor sleeps");
    }
}

/// A machine full of `nop` with `reti` at the handlers `returning`, and these values in IE and IP.
fn with_interrupts(ie: u8, ip: u8, returning: &[u8]) -> Machine<Lines> {
    let mut machine = machine_with(Lines::default(), &[]);
    machine.load(&Image::from_binary(0, &[0; 0x200]));
    for number in returning {
        machine.load(&Image::from_binary(8 * usize::from(*number) + 3, &[0x32]));
    }
    machine.bus.sfr[IE] = ie;
    machine.bus.sfr[IP] = ip;
    machine
}

#[test]
fn an_interrupt_calls_its_handler() {
    for number in 0..6 {
        let mut machine = with_interrupts(0x80 | 1 << number, 0, &[]);
        machine.device.requests = 1 << number;
        let (mut expected, clock) = (State::of(&machine), machine.bus.clock);
        machine.step().unwrap();
        expected.put(&vec![(Sp, 9), (Ram(8), 0x23), (Ram(9), 0x01), (Pc, 8 * number + 3)]);
        assert_eq!(expected.differences(&State::of(&machine)), Vec::<String>::new());
        assert_eq!(machine.device.entered, [number as u8]);
        assert_eq!((machine.bus.pc, machine.stack_peak), (START, 9));
        assert_eq!(machine.bus.clock - clock, 24);
    }
}

/// Notes when each of its methods is called.
#[derive(Default)]
struct Calls(Vec<(&'static str, u64)>);

impl Device for Calls {
    fn advance(&mut self, _: u32, bus: &mut Bus) {
        self.0.push(("advance", bus.clock));
    }

    fn read_sfr(&mut self, _: u8, _: bool, bus: &mut Bus) -> Option<u8> {
        self.0.push(("read", bus.clock));
        None
    }

    fn write_sfr(&mut self, _: u8, _: u8, bus: &mut Bus) -> bool {
        self.0.push(("write", bus.clock));
        false
    }

    fn interrupts(&self, bus: &Bus) -> u32 {
        u32::from(bus.clock == 12)
    }

    fn enter_interrupt(&mut self, _: u8, bus: &mut Bus) {
        self.0.push(("enter", bus.clock));
    }
}

#[test]
fn time_passes_before_the_accesses_of_an_instruction() {
    // inc p1
    let mut machine = machine_with(Calls::default(), &[0x05, 0x90]);
    machine.bus.sfr[IE] = 0x81;
    machine.step().unwrap();
    machine.step().unwrap();
    assert_eq!(machine.device.0, [("advance", 12), ("read", 12), ("write", 12), ("advance", 36), ("enter", 36)]);
}

#[test]
fn an_interrupt_needs_its_enable_bit_and_the_common_one() {
    for (ie, enters) in [(0x82, true), (0x02, false), (0x80, false), (0xbd, false), (0xbf, true)] {
        let mut machine = with_interrupts(ie, 0, &[]);
        machine.device.requests = 1 << 1;
        machine.step().unwrap();
        assert_eq!(machine.pc, if enters { 0x0b } else { START + 1 }, "IE {ie:#x}");
    }
}

#[test]
fn high_priority_goes_first_and_then_the_order_of_the_configuration() {
    let first = |ip, order: &[u8]| {
        let mut machine = with_interrupts(0xbf, ip, &[]);
        machine.config.interrupts.sort_by_key(|interrupt| order.iter().position(|n| *n == interrupt.number));
        machine.device.requests = 0b01_1010;
        machine.step().unwrap();
        machine.device.entered[0]
    };
    let ascending = [0, 1, 2, 3, 4, 5];
    assert_eq!(first(0, &ascending), 1);
    assert_eq!(first(1 << 4, &ascending), 4);
    assert_eq!(first(1 << 4 | 1 << 3, &ascending), 3);
    assert_eq!(first(1 << 5, &ascending), 1);
    assert_eq!(first(0, &[4, 3, 2, 1, 0, 5]), 4);
    assert_eq!(first(0x3f, &[0, 2, 3, 1, 4, 5]), 3);
}

#[test]
fn an_interrupt_without_a_priority_bit_is_of_low_priority() {
    let mut machine = with_interrupts(0xbf, 0xff, &[]);
    machine.config.interrupts[0].priority = None;
    machine.device.requests = 0b11;
    machine.step().unwrap();
    assert_eq!(machine.device.entered, [1]);
}

#[test]
fn only_high_priority_interrupts_a_handler_of_low_priority() {
    // Interrupts 1 and 3 are of low priority, 2 of high.
    let mut machine = with_interrupts(0xbf, 1 << 2, &[]);
    machine.load(&Image::from_binary(0x0b, &[0, 0, 0, 0x32]));
    machine.load(&Image::from_binary(0x13, &[0, 0x32]));
    let mut step = |requests: u32| {
        machine.device.requests |= requests;
        machine.step().unwrap();
        machine.pc
    };
    assert_eq!(step(1 << 1), 0x0b);
    assert_eq!(step(1 << 3 | 1 << 1), 0x0c);
    assert_eq!(step(1 << 2), 0x13);
    assert_eq!(step(1 << 2), 0x14);
    // The end of 2 goes back to the handler of 1, which does one instruction before 2 comes again.
    assert_eq!([step(0), step(0), step(0)], [0x0c, 0x0d, 0x13]);
    // Back in the handler of 1, the waiting ones of low priority stay out until its end.
    assert_eq!([step(0), step(0), step(0), step(0)], [0x14, 0x0d, 0x0e, START]);
    // One instruction of the program, and then they come in their order.
    assert_eq!([step(0), step(0)], [START + 1, 0x0b]);
    assert_eq!(machine.device.entered, [1, 2, 2, 1]);
}

#[test]
fn ret_does_not_end_a_handler() {
    let mut machine = with_interrupts(0xbf, 0, &[]);
    machine.load(&Image::from_binary(0x0b, &[0x22]));
    machine.device.requests = 1 << 1;
    machine.step().unwrap();
    machine.step().unwrap();
    machine.device.requests = 1 << 1;
    machine.run_for(Duration::from_micros(100)).unwrap();
    assert_eq!(machine.device.entered, [1]);
}

#[test]
fn one_more_instruction_runs_after_reti_and_after_an_access_to_ie_or_ip() {
    let after = |code: &[u8]| {
        let mut machine = with_interrupts(0xbf, 0, &[]);
        machine.load(&Image::from_binary(START.into(), code));
        put(&mut machine, &vec![(Sp, 0x31), (Ram(0x30), 0x80), (Ram(0x31), 0x01)]);
        machine.step().unwrap();
        machine.device.requests = 1;
        (0..5).position(|_| machine.step().is_ok() && !machine.device.entered.is_empty()).unwrap()
    };
    let held: [&[u8]; 9] = [
        &[0x32],             // reti
        &[0xe5, 0xa8],       // mov a,ie
        &[0x75, 0xa8, 0xbf], // mov ie,#0xbf
        &[0xd2, 0xaf],       // setb ea
        &[0xa2, 0xaf],       // mov c,ea
        &[0x75, 0xb8, 0x00], // mov ip,#0
        &[0xc2, 0xb8],       // clr px0
        &[0xc0, 0xb8],       // push ip
        &[0x85, 0x30, 0xb8], // mov ip,0x30
    ];
    for code in held {
        assert_eq!(after(code), 1, "{code:02x?}");
    }
    for code in [&[0x00][..], &[0x22], &[0xe5, 0x28], &[0xe5, 0x90], &[0xd2, 0x28], &[0x75, 0x87, 0x00]] {
        assert_eq!(after(code), 0, "{code:02x?}");
    }
}

#[test]
fn an_interrupt_that_finds_no_room_on_the_stack_is_a_fault() {
    let mut machine = with_interrupts(0xbf, 0, &[]);
    put(&mut machine, &vec![(Sp, 0xfe)]);
    machine.device.requests = 1;
    assert_fault(&mut machine, Fault::NoIram { pc: START, address: 0x100 });
    assert!(machine.device.entered.is_empty());
}

/// Answers for every address: 0xf0 from the latch and 0x0f from the pins. Notes the accesses and keeps the values.
#[derive(Default)]
struct Everywhere {
    reads: Vec<(u8, bool)>,
    writes: Vec<(u8, u8)>,
    xdata: Vec<(u16, Option<u8>)>,
}

impl Device for Everywhere {
    fn read_xdata(&mut self, address: u16, _: &mut Bus) -> Option<u8> {
        self.xdata.push((address, None));
        Some(0x5a)
    }

    fn write_xdata(&mut self, address: u16, value: u8, _: &mut Bus) -> bool {
        self.xdata.push((address, Some(value)));
        true
    }

    fn read_sfr(&mut self, address: u8, latch: bool, _: &mut Bus) -> Option<u8> {
        self.reads.push((address, latch));
        Some(if latch { 0xf0 } else { 0x0f })
    }

    fn write_sfr(&mut self, address: u8, value: u8, _: &mut Bus) -> bool {
        self.writes.push((address, value));
        true
    }
}

#[test]
fn instructions_that_write_back_read_the_latch_and_others_the_pins() {
    let accesses = |code: &[u8]| {
        let mut machine = machine_with(Everywhere::default(), code);
        put(&mut machine, &vec![(A, 0x3c), (Psw, CY)]);
        machine.step().unwrap();
        assert_eq!(machine.bus.sfr[sfr::P1], 0, "{code:02x?} wrote behind the back of the device");
        (machine.device.reads, machine.device.writes)
    };
    for (code, written) in [
        (&[0x05, 0x90][..], 0xf1),   // inc p1
        (&[0x15, 0x90], 0xef),       // dec p1
        (&[0x42, 0x90], 0xfc),       // orl p1,a
        (&[0x43, 0x90, 1], 0xf1),    // orl p1,#1
        (&[0x52, 0x90], 0x30),       // anl p1,a
        (&[0x53, 0x90, 0x11], 0x10), // anl p1,#0x11
        (&[0x62, 0x90], 0xcc),       // xrl p1,a
        (&[0x63, 0x90, 0xff], 0x0f), // xrl p1,#0xff
        (&[0xd5, 0x90, 0], 0xef),    // djnz p1,.
        (&[0x10, 0x97, 0], 0x70),    // jbc p1.7,.
        (&[0xb2, 0x90], 0xf1),       // cpl p1.0
        (&[0xc2, 0x94], 0xe0),       // clr p1.4
        (&[0xd2, 0x91], 0xf2),       // setb p1.1
        (&[0x92, 0x93], 0xf8),       // mov p1.3,c
    ] {
        let (reads, writes) = accesses(code);
        assert!(!reads.is_empty() && reads.iter().all(|read| *read == (0x90, true)), "{code:02x?}: {reads:?}");
        assert_eq!(writes, [(0x90, written)], "{code:02x?}");
    }
    // jbc of a bit that is 0 writes nothing.
    assert_eq!(accesses(&[0x10, 0x90, 0]).1, []);
    for code in [
        &[0xe5, 0x90][..], // mov a,p1
        &[0x25, 0x90],     // add a,p1
        &[0x35, 0x90],     // addc a,p1
        &[0x95, 0x90],     // subb a,p1
        &[0x45, 0x90],     // orl a,p1
        &[0x55, 0x90],     // anl a,p1
        &[0x65, 0x90],     // xrl a,p1
        &[0xc0, 0x90],     // push p1
        &[0x85, 0x90, 1],  // mov 1,p1
        &[0xa6, 0x90],     // mov @r0,p1
        &[0xa8, 0x90],     // mov r0,p1
        &[0xb5, 0x90, 0],  // cjne a,p1,.
        &[0x20, 0x90, 0],  // jb p1.0,.
        &[0x30, 0x90, 0],  // jnb p1.0,.
        &[0xa2, 0x90],     // mov c,p1.0
        &[0x72, 0x90],     // orl c,p1.0
        &[0xa0, 0x90],     // orl c,/p1.0
        &[0x82, 0x90],     // anl c,p1.0
        &[0xb0, 0x90],     // anl c,/p1.0
    ] {
        assert_eq!(accesses(code), (vec![(0x90, false)], vec![]), "{code:02x?}");
    }
    assert_eq!(accesses(&[0xc5, 0x90]), (vec![(0x90, false)], vec![(0x90, 0x3c)])); // xch a,p1
    for code in [&[0x75, 0x90, 0x3c][..], &[0xf5, 0x90], &[0xd0, 0x90], &[0x86, 0x90], &[0x88, 0x90]] {
        let (reads, writes) = accesses(code);
        assert_eq!((reads.len(), writes.len()), (0, 1), "{code:02x?}");
    }
}

#[test]
fn only_the_registers_of_the_processor_do_not_reach_the_device() {
    let own = [SP, DPL, DPH, PSW, ACC, REGISTER_B];
    for address in 0..=0xff {
        // inc direct
        let mut machine = machine_with(Everywhere::default(), &[0x05, address]);
        machine.step().unwrap();
        let expected = if address < 0x80 || own.contains(&address) { vec![] } else { vec![(address, true)] };
        assert_eq!(machine.device.reads, expected);
        assert_eq!(machine.device.writes.len(), expected.len());
    }
}

#[test]
fn a_device_answers_for_xdata_that_is_no_memory() {
    // movx a,@dptr; movx @r1,a, where P2 comes from the latch.
    let mut machine = machine_with(Everywhere::default(), &[0xe0, 0xf3]);
    machine.config.xdata = Ranges::default();
    put(&mut machine, &vec![(Dptr, 0x8001), (R(1), 0x42)]);
    let before = State::of(&machine).xdata;
    machine.step().unwrap();
    machine.step().unwrap();
    assert_eq!(machine.device.xdata, [(0x8001, None), (0xf042, Some(0x5a))]);
    assert_eq!(machine.device.reads, [(sfr::P2, true)]);
    assert_eq!(State::of(&machine).xdata, before);
}

/// Has a register at 0x8000 that may only be written, and nothing else.
struct WriteOnly;

impl Device for WriteOnly {
    fn read_xdata(&mut self, address: u16, bus: &mut Bus) -> Option<u8> {
        if address == 0x8000 {
            bus.fail("the register at 0x8000 cannot be read");
        }
        None
    }

    fn write_xdata(&mut self, address: u16, _: u8, bus: &mut Bus) -> bool {
        if address != 0x8000 {
            bus.fail("this is not the register");
        }
        true
    }
}

#[test]
fn the_reason_of_a_device_ends_the_run() {
    // movx a,@dptr with no memory behind the device: its reason counts, not the missing memory.
    let mut machine = machine_with(WriteOnly, &[0xe0]);
    machine.config.xdata = Ranges::default();
    put(&mut machine, &vec![(Dptr, 0x8000)]);
    let message = "the register at 0x8000 cannot be read".to_owned();
    assert_fault(&mut machine, Fault::Device { pc: START, message });
    put(&mut machine, &vec![(Dptr, 0x8001)]);
    assert_fault(&mut machine, Fault::NoXdata { pc: START, address: 0x8001 });

    // movx @dptr,a is done when the run ends, and the next step goes on after it.
    let mut machine = machine_with(WriteOnly, &[0xf0, 0x00]);
    put(&mut machine, &vec![(Dptr, 0x8001)]);
    let message = "this is not the register".to_owned();
    assert_eq!(machine.step(), Err(Fault::Device { pc: START, message }));
    assert_eq!(machine.pc, START + 1);
    assert_eq!(machine.step(), Ok(()));
}

/// Two banks of 32 KiB of program at 0x8000, the second one at 0x10000 of program memory.
struct Banks(usize);

impl Device for Banks {
    fn code_address(&self, address: u16, _: &Bus) -> Option<usize> {
        (address >= 0x8000).then_some(self.0 * 0x8000 + usize::from(address))
    }
}

#[test]
fn a_device_chooses_the_bank_of_the_program() {
    let mut machine = Machine::new(Config::default(), Banks(0));
    // Bank 0: mov a,#0; sjmp . Bank 1: movc a,@a+dptr; sjmp .
    machine.load(&Image::from_binary(0x8000, &[0x74, 0x00, 0x80, 0xfe]));
    machine.load(&Image::from_binary(0x1_0000, &[0x93, 0x80, 0xfe]));
    machine.pc = 0x8000;
    machine.step().unwrap();
    assert!(machine.is_halted());
    machine.device.0 = 1;
    machine.pc = 0x8000;
    machine.bus.sfr[DPH] = 0x80;
    machine.step().unwrap();
    assert_eq!((machine.pc, machine.bus.sfr[ACC]), (0x8001, 0x93));
    assert!(machine.is_halted());
    machine.pc = 0x8003;
    assert_fault(&mut machine, Fault::NoCode { pc: 0x8003, address: 0x8003 });
}

#[test]
fn each_instruction_takes_the_time_of_the_configuration() {
    // nop; mul ab; ljmp
    let mut machine = machine_with(Lines::default(), &[0x00, 0xa4, 0x02, 0x00, 0x00]);
    for _ in 0..3 {
        machine.step().unwrap();
    }
    assert_eq!(machine.device.advances, [(12, 12), (48, 60), (24, 84)]);

    let mut machine = with_interrupts(0x81, 0, &[]);
    machine.config.clocks_per_cycle = 1;
    machine.config.cycles[0x00] = 3;
    machine.config.interrupt_cycles = 5;
    machine.step().unwrap();
    machine.device.requests = 1;
    machine.step().unwrap();
    assert_eq!(machine.device.advances, [(3, 3), (5, 8)]);
}

#[test]
fn a_device_sees_where_the_program_is() {
    struct Trace(Vec<u16>);
    impl Device for Trace {
        fn advance(&mut self, _: u32, bus: &mut Bus) {
            self.0.push(bus.pc);
        }
    }
    let mut machine = machine_with(Trace(Vec::new()), &[0x74, 0x01, 0x80, 0xfc]);
    for _ in 0..3 {
        machine.step().unwrap();
    }
    assert_eq!(machine.device.0, [START, START + 2, START]);
}

#[test]
fn stack_peak_is_the_highest_value_after_a_push_or_a_call() {
    // push 0; pop 0; mov sp,#0x40; push 0; mov sp,#7; push 0; acall 0x100
    let code = [0xc0, 0x00, 0xd0, 0x00, 0x75, 0x81, 0x40, 0xc0, 0x00, 0x75, 0x81, 0x07, 0xc0, 0x00, 0x31, 0x00];
    let mut machine = machine_with((), &code);
    let peaks: Vec<_> = std::iter::from_fn(|| machine.step().ok().map(|()| machine.stack_peak)).collect();
    assert_eq!(peaks, [8, 8, 8, 0x41, 0x41, 0x41, 0x41]);
}

#[test]
fn a_reset_starts_over_but_keeps_ram() {
    let mut machine = with_interrupts(0x81, 0x01, &[]);
    machine.device.requests = 1;
    machine.step().unwrap();
    machine.step().unwrap();
    let ram = machine.bus.iram;
    machine.reset();
    let mut registers = sfr::Registers::default();
    registers[SP] = 7;
    assert_eq!(machine.bus.sfr, registers);
    assert_eq!((machine.pc, machine.bus.clock, machine.stack_peak, machine.bus.iram), (0, 0, 0, ram));
    // The handler that ran does not keep its interrupt out any more.
    machine.bus.sfr[IE] = 0x81;
    machine.device.requests = 1;
    machine.step().unwrap();
    assert_eq!(machine.pc, 0x03);
}

#[test]
fn an_enabled_interrupt_ends_both_kinds_of_sleep() {
    for (pcon, advances) in [(0x81, 3), (0x82, 0), (0x83, 0)] {
        let mut machine = with_interrupts(0x82, 0, &[1]);
        // mov pcon,#pcon; mov 0x30,#0x77
        machine.load(&Image::from_binary(START.into(), &[0x75, 0x87, pcon, 0x75, 0x30, 0x77]));
        machine.step().unwrap();
        machine.device.advances.clear();
        let clock = machine.bus.clock;
        // Interrupt 0 is not enabled.
        machine.device.requests = 1 << 0;
        for _ in 0..3 {
            machine.step().unwrap();
        }
        assert_eq!((machine.pc, machine.bus.clock - clock), (START + 3, 36), "PCON {pcon:#x}");
        assert_eq!(machine.device.advances.len(), advances, "PCON {pcon:#x}");

        machine.device.requests = 1 << 1;
        machine.step().unwrap();
        assert_eq!((machine.pc, machine.bus.sfr[PCON]), (0x0b, 0x80));
        assert_eq!(machine.device.advances.len(), advances + 1);
        machine.step().unwrap();
        machine.step().unwrap();
        assert_eq!((machine.pc, machine.bus.iram[0x30]), (START + 6, 0x77));
    }
}

#[test]
fn a_run_ends_in_power_down() {
    let mut machine = with_interrupts(0x82, 0, &[]);
    machine.bus.sfr[PCON] = 0x02;
    machine.run_for(Duration::from_millis(1)).unwrap();
    assert_eq!((machine.bus.clock, machine.pc), (12_000, START));
}

#[test]
fn a_program_is_halted_if_no_interrupt_can_come() {
    // Code at START, PCON, IE, IP, and whether it is the end.
    let sjmp = &[0x80, 0xfe][..];
    for (code, pcon, ie, ip, halted) in [
        (sjmp, 0, 0x00, 0, true),
        (&[0x02, 0x01, 0x23], 0, 0x00, 0, true), // ljmp .
        (&[0x21, 0x23], 0, 0x00, 0, true),       // ajmp .
        (&[0x80, 0xfd], 0, 0x00, 0, false),
        (&[0x02, 0x01, 0x24], 0, 0x00, 0, false),
        (&[0x41, 0x23], 0, 0x00, 0, false),
        (&[0x30, 0x90, 0xfd], 0, 0x00, 0, false), // jnb p1.0,.
        (&[0x00], 0, 0x00, 0, false),
        (&[], 0, 0x00, 0, false),
        (&[0x00], 0x01, 0x00, 0, true),
        (&[0x00], 0x02, 0x00, 0, true),
        // EA without an interrupt, an interrupt without EA, and both.
        (sjmp, 0, 0x80, 0, true),
        (sjmp, 0, 0x3f, 0, true),
        (sjmp, 0, 0x81, 0, false),
        (&[0x00], 0x01, 0x81, 0, false),
        (&[0x00], 0x02, 0x81, 0, false),
    ] {
        let mut machine = machine_with((), code);
        for (address, value) in [(PCON, pcon), (IE, ie), (IP, ip)] {
            machine.bus.sfr[address] = value;
        }
        assert_eq!(machine.is_halted(), halted, "{code:02x?} with PCON {pcon:#x} and IE {ie:#x}");
    }
    // In a handler of low priority only an interrupt of high priority can still come, in one of high priority none.
    for (ie, ip, halted) in [(0x83, 0x00, true), (0x83, 0x02, false), (0x81, 0x02, true), (0x83, 0x03, true)] {
        let mut machine = with_interrupts(ie, ip, &[]);
        machine.load(&Image::from_binary(0x03, sjmp));
        machine.device.requests = 1;
        machine.step().unwrap();
        assert_eq!((machine.pc, machine.is_halted()), (0x03, halted), "IE {ie:#x}, IP {ip:#x}");
    }
}

/// Random contents of all program memory, run from random places with interrupts and registers that answer.
#[test]
fn no_program_makes_the_emulator_panic() {
    let mut state = 0x2545_f491_4f6c_dd1du64;
    let mut random = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for iram_size in [128, 256] {
        let program: Vec<u8> = (0..0x1_0000).map(|_| random() as u8).collect();
        let config = Config { iram_size, xdata: [0..=0x3fff, 0x8000..=0xbfff].into(), ..Config::default() };
        let mut machine = Machine::new(config, Lines::default());
        machine.load(&Image::from_binary(0, &program));
        let mut faults = 0;
        for _ in 0..300_000 {
            machine.device.requests |= random() as u32 & random() as u32 & random() as u32 & 0x3f;
            let pc = machine.pc;
            if let Err(fault) = machine.step() {
                assert_eq!((machine.pc, fault.pc()), (pc, pc));
                machine.pc = random() as u16;
                machine.bus.sfr[SP] = random() as u8 & 0x7f;
                faults += 1;
            }
            // Random programs soon end in a small loop.
            if machine.is_halted() || random().is_multiple_of(50) {
                machine.reset();
                machine.pc = random() as u16;
                machine.bus.sfr[IE] = 0xbf;
            }
            assert_eq!(machine.registers().psw & 1, (machine.registers().a.count_ones() % 2) as u8);
        }
        let entered = machine.device.entered.len();
        assert!(faults > 500 && entered > 500, "only {faults} faults and {entered} interrupts");
    }
}
