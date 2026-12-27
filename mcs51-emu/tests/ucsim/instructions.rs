//! Single instructions with random operands from random states.
//!
//! An image holds many cases. Each one sets the registers and the operands, does one instruction and arrives at a
//! landing, which knows its own address. The state then goes to a record in XDATA; all of internal RAM and the special
//! function registers follow after every few cases. So one comparison of the machines at the end covers all cases, and
//! the clock covers their lengths.

use std::ops::Range;

use mcs51_emu::{Image, sfr};

use crate::random::Random;
use crate::s51::End;

/// Cases in one image.
pub const CASES: usize = 500;
/// Cases between two dumps of internal RAM.
const INTERVAL: usize = 10;

/// Bytes of the code that sets up a case.
const SETUP: usize = 36;
/// Bytes of a landing.
const LANDING: usize = 13;
/// The code that sets up the first case. The others follow.
const SETUPS: usize = 0x0300;
/// XDATA that the cases must leave alone: the place of the next record and the address of the next setup.
const POINTERS: u16 = 0xfffc;

/// The special function registers that act as memory while no peripheral runs, and those of the processor.
fn special() -> impl Iterator<Item = u8> {
    const WITH_EFFECTS: [u8; 8] = [sfr::P3, sfr::PCON, sfr::TCON, sfr::TMOD, sfr::SCON, sfr::SBUF, sfr::IE, sfr::T2CON];
    (0x80..=0xff).filter(|address| !WITH_EFFECTS.contains(address))
}

/// What follows the first byte of an instruction.
#[derive(Clone, Copy, PartialEq)]
enum Operand {
    Immediate,
    Direct,
    Bit,
    Relative,
    /// The low byte of an address in the same 2 KiB. The high bits are in the first byte.
    Address11,
    Address16,
}

/// The operands of every instruction, in the order of their bytes.
fn operands(opcode: u8) -> &'static [Operand] {
    use Operand::*;
    match opcode {
        0x02 | 0x12 => &[Address16],
        0x10 | 0x20 | 0x30 => &[Bit, Relative],
        0x40 | 0x50 | 0x60 | 0x70 | 0x80 | 0xd8..=0xdf => &[Relative],
        0x72 | 0x82 | 0x92 | 0xa0 | 0xa2 | 0xb0 | 0xb2 | 0xc2 | 0xd2 => &[Bit],
        0x43 | 0x53 | 0x63 | 0x75 => &[Direct, Immediate],
        0x42 | 0x52 | 0x62 | 0xc0 | 0xd0 => &[Direct],
        0x85 => &[Direct, Direct],
        0x90 => &[Immediate, Immediate],
        0xb5 => &[Direct, Relative],
        0xb4 | 0xb6..=0xbf => &[Immediate, Relative],
        0xd5 => &[Direct, Relative],
        0x05 | 0x15 | 0x25 | 0x35 | 0x45 | 0x55 | 0x65 | 0x95 | 0xc5 | 0xe5 | 0xf5 => &[Direct],
        0x86..=0x8f | 0xa6..=0xaf => &[Direct],
        0x24 | 0x34 | 0x44 | 0x54 | 0x64 | 0x74 | 0x94 | 0x76..=0x7f => &[Immediate],
        _ if opcode & 0x0f == 0x01 => &[Address11],
        _ => &[],
    }
}

/// An image of cases and where it ends.
pub struct Batch {
    pub image: Image,
    pub end: End,
}

pub fn batch(random: &mut Random) -> Batch {
    let mut code = Code { bytes: (0..0x1_0000).map(|_| random.byte()).collect(), used: vec![false; 0x1_0000] };
    let monitor = monitor();
    assert!(monitor.len() <= SETUPS);
    let blocks = CASES + CASES / INTERVAL;
    let end = SETUPS + blocks * SETUP;
    code.put(0, &monitor);
    code.used[..end + 2].fill(true);
    // One after the other, so that every batch has them all.
    let mut opcodes = (0..=0xff).filter(|opcode| *opcode != 0xa5).cycle().skip(random.below(0xff));
    for block in 0..blocks {
        let place = SETUPS + block * SETUP;
        if block % (INTERVAL + 1) == INTERVAL {
            code.put(place, &[0x02, (DUMP >> 8) as u8, DUMP as u8]);
        } else {
            case(&mut code, place, opcodes.next().expect("they go around"), random);
        }
    }
    code.put(end, &[0x80, 0xfe]);
    Batch {
        image: Image::from_binary(0, &code.bytes),
        end: End::Before { address: end as u16, limit: blocks as u64 * 100_000 },
    }
}

struct Code {
    bytes: Vec<u8>,
    used: Vec<bool>,
}

impl Code {
    fn put(&mut self, address: usize, bytes: &[u8]) {
        self.bytes[address..address + bytes.len()].copy_from_slice(bytes);
        self.used[address..address + bytes.len()].fill(true);
    }

    fn is_free(&self, range: Range<usize>) -> bool {
        self.used.get(range).is_some_and(|used| !used.contains(&true))
    }
}

/// Writes one case with its setup at `setup`.
fn case(code: &mut Code, setup: usize, opcode: u8, random: &mut Random) {
    loop {
        // `ajmp` and `acall` take the 2 KiB of the next instruction, so the ends of a block of 2 KiB matter.
        let block_end = opcode & 0x0f == 0x01 && random.once_in(4);
        let address = random.below(0x1_0000) & if block_end { 0xf800 } else { 0xffff };
        let address = if block_end { address | 0x7fc | random.below(4) } else { address };
        if try_case(code, setup, opcode, address, random).is_some() {
            return;
        }
    }
}

/// `None` if there is no room for the case at `address`.
fn try_case(code: &mut Code, setup: usize, opcode: u8, address: usize, random: &mut Random) -> Option<()> {
    let operands = operands(opcode);
    let length = 1 + operands.iter().map(|operand| if *operand == Operand::Address16 { 2 } else { 1 }).sum::<usize>();
    let next = address + length;
    if !code.is_free(address..next + LANDING) {
        return None;
    }

    // Where the instruction goes if it jumps.
    let far = random.below(0x1_0000);
    let target = match opcode {
        _ if operands.contains(&Operand::Relative) => (next + random.below(0x100)).checked_sub(0x80)?,
        _ if operands.contains(&Operand::Address11) => next & 0xf800 | far & 0x07ff,
        _ => far,
    };
    let jumps = operands.contains(&Operand::Relative)
        || operands.contains(&Operand::Address11)
        || matches!(opcode, 0x02 | 0x12 | 0x22 | 0x32 | 0x73);
    let apart = target >= next + LANDING || target + LANDING <= address;
    if jumps && target != next && !(apart && code.is_free(target..target + LANDING)) {
        return None;
    }

    // The registers. A stack that wraps around the end of internal RAM ends the run of the emulator.
    let [target_high, target_low] = (target as u16).to_be_bytes();
    let a = random.operand();
    let b = random.operand();
    let psw = random.byte();
    let mut dptr = random.next() as u16;
    let mut pointers = [random.byte(), random.byte()];
    let mut pointed = [random.operand(), random.operand()];
    let mut sp = random.byte();
    match opcode {
        0x73 => dptr = (target as u16).wrapping_sub(a.into()),
        0x22 | 0x32 => {
            sp = sp.max(1);
            pointers = [sp, sp - 1];
            // The setup would change its own pointers.
            if pointers.iter().any(|pointer| pointer & 0xfe == psw & 0x18) {
                return None;
            }
            pointed = [target_high, target_low];
        }
        0xc0 => sp = sp.min(0xfe),
        0xd0 => sp = sp.max(1),
        0x12 => sp = sp.min(0xfd),
        _ if opcode & 0x1f == 0x11 => sp = sp.min(0xfd),
        0xe0 | 0xf0 if dptr >= POINTERS => return None,
        // ucsim reads nothing past the end of program memory.
        0x83 if next + usize::from(a) > 0xffff => return None,
        0x93 if usize::from(dptr) + usize::from(a) > 0xffff => return None,
        _ => {}
    }
    let port2 = random.byte().min(POINTERS.to_be_bytes()[0] - 1);

    // The instruction and a value for the memory that it names.
    let mut instruction = vec![opcode];
    let mut place = random.below(0x80) as u8;
    for operand in operands {
        match operand {
            Operand::Immediate => instruction.push(random.operand()),
            Operand::Direct | Operand::Bit => {
                place = if random.once_in(2) {
                    random.below(0x80) as u8
                } else if random.once_in(2) {
                    random.pick(&[sfr::ACC, sfr::B, sfr::PSW, sfr::SP, sfr::DPL, sfr::DPH])
                } else {
                    let special: Vec<_> = special().collect();
                    random.pick(&special)
                };
                if opcode == 0xc0 && place == sfr::SP {
                    return None;
                }
                if *operand == Operand::Bit {
                    place = if place < 0x80 { 0x20 + place % 0x10 } else { place & 0xf8 };
                    if !special().chain(0..0x80).any(|address| address == place) {
                        return None;
                    }
                    let base = if place < 0x80 { (place - 0x20) * 8 } else { place };
                    instruction.push(base + random.below(8) as u8);
                } else {
                    instruction.push(place);
                }
            }
            Operand::Relative => instruction.push((target as u8).wrapping_sub(next as u8)),
            Operand::Address11 => {
                instruction[0] = opcode & 0x1f | (target_high & 7) << 5;
                instruction.push(target_low);
            }
            Operand::Address16 => instruction.extend([target_high, target_low]),
        }
    }

    let [dph, dpl] = dptr.to_be_bytes();
    let [high, low] = (address as u16).to_be_bytes();
    let register = opcode & 7;
    #[rustfmt::skip]
    let bytes = [
        0x75, sfr::PSW, psw,            // mov psw,#psw
        0x75, sfr::P2, port2,           // mov p2,#port2
        0x75, place, random.operand(),  // mov place,#value
        0x75, sfr::PSW, psw,            // mov psw,#psw         the place may have been psw
        0x78 + register, random.operand(), // mov rn,#value
        0x78, pointers[0],              // mov r0,#pointer
        0x79, pointers[1],              // mov r1,#pointer
        0x76, pointed[0],               // mov @r0,#value
        0x77, pointed[1],               // mov @r1,#value
        0x75, sfr::B, b,                // mov b,#b
        0x90, dph, dpl,                 // mov dptr,#dptr
        0x75, sfr::SP, sp,              // mov sp,#sp
        0x74, a,                        // mov a,#a
        0x02, high, low,                // ljmp address
    ];
    assert_eq!(bytes.len(), SETUP);
    code.put(setup, &bytes);
    code.put(address, &instruction);
    let mut land = |address| code.put(address, &landing(place == sfr::PSW, random));
    land(next);
    if jumps && target != next {
        land(target);
    }
    Some(())
}

/// Code that ends a case. It may use any stack pointer, and its own address goes on the stack.
fn landing(after_psw: bool, random: &mut Random) -> [u8; LANDING] {
    let keep = random.below(0x80) as u8;
    let stack = 8 + random.below(0xe0) as u8;
    let [high, low] = CAPTURE.to_be_bytes();
    // Instructions that do nothing; the first one lets ucsim see the parity of A after a write to PSW.
    let [first, second] = if after_psw { [0x44, 0x00] } else { [0x00, 0x00] };
    #[rustfmt::skip]
    let bytes = [
        first, second,          // orl a,#0 or nop; nop
        0x85, sfr::SP, keep,    // mov keep,sp
        0x75, sfr::SP, stack,   // mov sp,#stack
        0xc0, keep,             // push keep
        0x12, high, low,        // lcall CAPTURE
    ];
    bytes
}

const START: u16 = 0x0040;
const CAPTURE: u16 = 0x0060;
const DUMP: usize = 0x00c0;

/// The code around the cases: START, CAPTURE and DUMP. The last two go on with the next setup.
fn monitor() -> Vec<u8> {
    let [pointers_high, pointers_low] = POINTERS.to_be_bytes();
    let [setups_high, setups_low] = (SETUPS as u16).to_be_bytes();
    let [start_high, start_low] = START.to_be_bytes();
    let mut monitor = vec![0x02, start_high, start_low];

    monitor.resize(START.into(), 0);
    #[rustfmt::skip]
    monitor.extend([
        0x90, pointers_high, pointers_low,          // mov dptr,#POINTERS
        0xe4, 0xf0, 0xa3, 0xf0, 0xa3,               // the first record is at 0
        0x74, setups_low, 0xf0, 0xa3,               // mov a,#low; movx @dptr,a; inc dptr
        0x74, setups_high, 0xf0,
        0x02, setups_high, setups_low,              // ljmp SETUPS
    ]);

    let write = [0xf0, 0xa3]; // movx @dptr,a; inc dptr
    #[rustfmt::skip]
    let load_record = [
        0x90, pointers_high, pointers_low,          // mov dptr,#POINTERS
        0xe0, 0xc0, sfr::ACC, 0xa3, 0xe0,           // movx a,@dptr; push acc; inc dptr; movx a,@dptr
        0xd0, sfr::DPL, 0xf5, sfr::DPH,             // pop dpl; mov dph,a
    ];
    // The record moves to `dptr`, and the next setup is SETUP bytes further on.
    #[rustfmt::skip]
    let go_on = [
        0xe5, sfr::DPL, 0x85, sfr::DPH, sfr::B,     // mov a,dpl; mov b,dph
        0x90, pointers_high, pointers_low,          // mov dptr,#POINTERS
        0xf0, 0xa3, 0xe5, sfr::B, 0xf0, 0xa3,       // movx @dptr,a; inc dptr; mov a,b; movx @dptr,a; inc dptr
        0xe0, 0x24, SETUP as u8, 0xf0,              // movx a,@dptr; add a,#SETUP; movx @dptr,a
        0xf5, sfr::B, 0xa3,                         // mov b,a; inc dptr
        0xe0, 0x34, 0x00, 0xf0,                     // movx a,@dptr; addc a,#0; movx @dptr,a
        0x85, sfr::B, sfr::DPL, 0xf5, sfr::DPH,     // mov dpl,b; mov dph,a
        0xe4, 0x73,                                 // clr a; jmp @a+dptr
    ];

    monitor.resize(CAPTURE.into(), 0);
    for register in [sfr::ACC, sfr::PSW, sfr::DPL, sfr::DPH, sfr::B] {
        monitor.extend([0xc0, register]); // push register
    }
    monitor.extend(load_record);
    for _ in ["B", "DPH", "DPL", "PSW", "ACC", "high byte of the address", "low byte", "SP"] {
        monitor.extend([0xd0, sfr::ACC]); // pop acc
        monitor.extend(write);
    }
    monitor.extend(go_on);

    assert!(monitor.len() <= DUMP);
    monitor.resize(DUMP, 0);
    #[rustfmt::skip]
    monitor.extend([
        0x75, sfr::PSW, 0x00, 0x85, 0x00, sfr::B,   // mov psw,#0; mov b,0x00
        0x90, pointers_high, pointers_low,          // mov dptr,#POINTERS
        0xe0, 0xf8, 0xa3, 0xe0,                     // movx a,@dptr; mov r0,a; inc dptr; movx a,@dptr
        0xf5, sfr::DPH, 0x88, sfr::DPL,             // mov dph,a; mov dpl,r0
        0xe5, sfr::B, 0xf0, 0xa3, 0x78, 0x01,       // mov a,b; movx @dptr,a; inc dptr; mov r0,#1
        0xe6, 0xf0, 0xa3, 0x08, 0xb8, 0x00, 0xf9,   // 1$: mov a,@r0; movx @dptr,a; inc dptr; inc r0; cjne r0,#0,1$
    ]);
    for register in special() {
        monitor.extend([0xe5, register]); // mov a,register
        monitor.extend(write);
    }
    monitor.extend(go_on);
    monitor
}
