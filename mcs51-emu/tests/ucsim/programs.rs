//! Random programs with loops, calls, a stack, timers and interrupts.
//!
//! A program is a tree of parts. Whatever parts one takes away, the rest is a program, so a long program that shows a
//! difference can be made short.

use mcs51_emu::{Image, sfr};

use crate::random::Random;

/// Internal RAM up to here belongs to the instructions. Then come the counters of the loops and, from 0x80 up, the stack.
const COUNTERS: u8 = 0x70;
const STACK: u8 = 0x7f;
/// Random bytes for `movc`.
const TABLE: usize = 0x0040;
const CODE: usize = 0x0140;
const INTERRUPTS: usize = 6;

/// The bit of SCON that lets the serial port receive. In mode 0 it then reads the pin, which ucsim does not.
const REN: u8 = 0x10;

/// Registers that instructions use like RAM.
const REGISTERS: [u8; 20] = [
    sfr::ACC,
    sfr::ACC,
    sfr::B,
    sfr::DPL,
    sfr::DPH,
    sfr::P0,
    sfr::P1,
    sfr::P2,
    sfr::TL0,
    sfr::TH0,
    sfr::TL1,
    sfr::TH1,
    sfr::RCAP2L,
    sfr::RCAP2H,
    sfr::TL2,
    sfr::TH2,
    // Two that the 8052 does not have.
    0xc0,
    0xd8,
    0xe8,
    0xf8,
];

#[derive(Clone, Debug)]
enum Part {
    /// Instructions that belong together and do not jump.
    Straight(Vec<u8>),
    /// The parts run if the conditional jump, which lacks its distance, does not jump.
    Unless(Vec<u8>, Vec<Part>),
    Loop(u8, Vec<Part>),
    /// The first direct address goes on the stack, the parts run, and the top of the stack goes to the second one.
    Keep(u8, u8, Vec<Part>),
    /// A call of a function with a higher number.
    Call(usize),
}

#[derive(Clone, Debug)]
pub struct Program {
    /// The first function runs again and again.
    functions: Vec<Vec<Part>>,
    handlers: Vec<Vec<Part>>,
    /// What the registers hold at the start: address and value.
    setup: Vec<(u8, u8)>,
    table: Vec<u8>,
}

impl Program {
    pub fn random(random: &mut Random) -> Program {
        let functions = 1 + random.below(5);
        let mut setup = vec![(sfr::SP, STACK)];
        setup.push((sfr::TMOD, timer_modes(random)));
        for register in [sfr::TL0, sfr::TH0, sfr::TL1, sfr::TH1, sfr::RCAP2L, sfr::RCAP2H, sfr::IP] {
            setup.push((register, random.operand()));
        }
        // The external interrupts wait for an edge, so that the program can set their requests itself.
        setup.push((sfr::TCON, random.byte() | 0x05));
        setup.push((sfr::T2CON, random.byte() & 0xcd));
        setup.push((sfr::SCON, random.byte() & !REN));
        setup.push((sfr::PCON, random.byte() & 0x80));
        if !random.once_in(4) {
            setup.push((sfr::IE, random.byte() | 0x80));
        }
        let mut handlers: Vec<_> = (0..INTERRUPTS).map(|_| parts(random, 1, functions..functions)).collect();
        // Nothing else takes back the requests of the serial port and of timer 2.
        handlers[4].push(Part::Straight(vec![0xc2, sfr::SCON + 1, 0xc2, sfr::SCON]));
        handlers[5].push(Part::Straight(vec![0xc2, sfr::T2CON + 7, 0xc2, sfr::T2CON + 6]));
        Program {
            functions: (0..functions).map(|number| parts(random, 3, number..functions)).collect(),
            handlers,
            setup,
            table: (0..CODE - TABLE).map(|_| random.byte()).collect(),
        }
    }

    pub fn image(&self) -> Image {
        let mut code = vec![0; TABLE];
        code.extend(&self.table);
        let mut counter = COUNTERS;
        let mut addresses = vec![0; self.functions.len()];
        for (number, parts) in self.functions.iter().enumerate().skip(1).rev() {
            addresses[number] = code.len();
            assemble(&mut code, parts, &addresses, &mut counter);
            code.push(0x22); // ret
        }
        for (number, parts) in self.handlers.iter().enumerate() {
            let vector = 8 * number + 3;
            let [high, low] = (code.len() as u16).to_be_bytes();
            code[vector..vector + 3].copy_from_slice(&[0x02, high, low]); // ljmp
            // A handler leaves DPTR as it was, since it may come between `mov dptr,#TABLE` and `movc`.
            code.extend([0xc0, sfr::DPL, 0xc0, sfr::DPH]); // push
            assemble(&mut code, parts, &addresses, &mut counter);
            code.extend([0xd0, sfr::DPH, 0xd0, sfr::DPL, 0x32]); // pop; reti
        }
        let [high, low] = (code.len() as u16).to_be_bytes();
        code[..3].copy_from_slice(&[0x02, high, low]); // ljmp
        for (register, value) in &self.setup {
            code.extend([0x75, *register, *value]); // mov register,#value
        }
        let [high, low] = (code.len() as u16).to_be_bytes();
        assemble(&mut code, &self.functions[0], &addresses, &mut counter);
        code.extend([0x02, high, low]); // ljmp
        code.extend(&self.table); // for `movc a,@a+pc` near the end
        Image::from_binary(0, &code)
    }

    /// The addresses of the first and the last byte of the code.
    pub fn extent(&self) -> (u16, u16) {
        let length: usize = self.image().segments().map(|(_, bytes)| bytes.len()).sum();
        (CODE as u16, (length - self.table.len() - 1) as u16)
    }

    /// The shortest program found by taking away parts for which `fails` is still true.
    pub fn reduce(mut self, mut fails: impl FnMut(&Program) -> bool) -> Program {
        let mut size = self.size();
        while size > 0 {
            let mut start = 0;
            while start < self.size() {
                let mut shorter = self.clone();
                let mut position = 0;
                for parts in shorter.functions.iter_mut().chain(&mut shorter.handlers) {
                    remove(parts, start..start + size, &mut position);
                }
                let mut unused = position..position + shorter.setup.len();
                shorter.setup.retain(|(register, _)| {
                    let place = unused.next().expect("there is one for each");
                    [sfr::SP, sfr::TCON].contains(register) || !(start..start + size).contains(&place)
                });
                if shorter.size() < self.size() && fails(&shorter) {
                    self = shorter;
                } else {
                    start += size;
                }
            }
            size = if size > self.size() { self.size() / 2 } else { size / 2 };
        }
        self
    }

    fn size(&self) -> usize {
        self.functions.iter().chain(&self.handlers).map(|parts| count(parts)).sum::<usize>() + self.setup.len()
    }
}

/// A value for TMOD. ucsim stops timer 1 while timer 0 is in mode 3, so it is stopped anyway. No timer counts pulses on a
/// pin: ucsim counts something else.
fn timer_modes(random: &mut Random) -> u8 {
    let modes = random.byte() & 0xbb;
    if modes & 0x03 == 0x03 { modes | 0x30 } else { modes }
}

/// Random parts. They may call the functions `callable`, except the first one, which they belong to.
fn parts(random: &mut Random, depth: u8, callable: std::ops::Range<usize>) -> Vec<Part> {
    let count = 1 + random.below(if depth == 3 { 12 } else { 6 });
    let part = |random: &mut Random| {
        let inner = |random: &mut Random| parts(random, depth - 1, callable.clone());
        match random.below(16) {
            0 | 1 if depth > 0 => Part::Unless(condition(random), inner(random)),
            2 if depth > 0 => Part::Loop(1 + random.below(6) as u8, inner(random)),
            3 | 4 if depth > 0 => {
                let register = random.pick(&[sfr::ACC, sfr::B, sfr::DPL, sfr::DPH, sfr::PSW, 0x00, 0x01, 0x30]);
                let other = random.pick(&[sfr::ACC, sfr::B, sfr::DPL, 0x07, 0x2f, 0x31]);
                // A copy of PSW may not go to PSW, as its parity would stay in ucsim.
                let to = if register == sfr::PSW || random.once_in(2) { other } else { register };
                Part::Keep(register, to, inner(random))
            }
            5 if callable.len() > 1 => Part::Call(callable.start + 1 + random.below(callable.len() - 1)),
            _ => Part::Straight(straight(random)),
        }
    };
    (0..count).map(|_| part(random)).collect()
}

/// A conditional jump without its last byte, the distance.
fn condition(random: &mut Random) -> Vec<u8> {
    let register = random.below(8) as u8;
    match random.below(9) {
        0 => vec![random.pick(&[0x40, 0x50, 0x60, 0x70])],  // jc, jnc, jz, jnz
        1 => vec![random.pick(&[0x20, 0x30]), bit(random)], // jb, jnb
        2 => vec![0x10, bit(random)],                       // jbc
        3 => vec![0xb4, random.operand()],                  // cjne a,#value
        4 => vec![0xb5, direct(random)],                    // cjne a,direct
        5 => vec![0xb6 + (register & 1), random.operand()], // cjne @ri,#value
        6 => vec![0xb8 + register, random.operand()],       // cjne rn,#value
        7 => vec![0xd5, direct(random)],                    // djnz direct
        _ => vec![0xd8 + register],                         // djnz rn
    }
}

fn direct(random: &mut Random) -> u8 {
    if random.once_in(3) { random.pick(&REGISTERS) } else { random.below(COUNTERS.into()) as u8 }
}

/// A bit that the program may read and write.
fn bit(random: &mut Random) -> u8 {
    let position = random.below(8) as u8;
    match random.below(8) {
        0 => sfr::PSW + random.pick(&[1, 2, 5, 6, 7]), // not the parity flag and the register bank
        1 => sfr::ACC + position,
        2 => random.pick(&[sfr::P0, sfr::P1, sfr::P2, sfr::P3]) + position,
        3 if random.once_in(3) => sfr::T2CON + random.pick(&[2, 6, 7]),
        3 if random.once_in(3) => sfr::SCON + random.pick(&[0, 1, 2, 3, 5, 6, 7]), // not REN
        3 => sfr::TCON + random.pick(&[1, 3, 4, 5, 6, 7]), // not the kind of the external interrupts
        _ => random.below(0x80) as u8,
    }
}

/// An instruction that goes on with the next one, with what it needs before it.
fn straight(random: &mut Random) -> Vec<u8> {
    let register = random.below(8) as u8;
    match random.below(12) {
        // An address for `movx` and `movc`. The table has 256 bytes.
        0 => {
            let [high, low] = (TABLE as u16).to_be_bytes();
            return match random.below(5) {
                0 => vec![0x90, high, low, 0x93],                  // mov dptr,#TABLE; movc a,@a+dptr
                1 => vec![0x83],                                   // movc a,@a+pc
                2 => vec![random.pick(&[0xe2, 0xe3, 0xf2, 0xf3])], // movx with @ri
                _ => vec![random.pick(&[0xe0, 0xf0])],             // movx with @dptr
            };
        }
        1 => return vec![0x90, random.byte(), random.byte()], // mov dptr,#value
        2 => return vec![random.pick(&[0x43, 0x63]), sfr::PSW, random.byte() & !1], // orl, xrl psw,#value
        3 => return vec![0x53, sfr::PSW, random.byte() | 1],  // anl psw,#value
        4 if random.once_in(3) => return vec![0x75, sfr::TMOD, timer_modes(random)], // mov tmod,#modes
        4 if random.once_in(8) => return vec![0x75, sfr::SCON, random.byte() & !REN], // mov scon,#value
        4 if random.once_in(2) => {
            // mov, orl, anl or xrl with a constant
            let operation = random.pick(&[0x75, 0x75, 0x43, 0x53, 0x63]);
            if random.once_in(2) {
                return vec![operation, sfr::IE, random.byte()];
            }
            // clr ea; operation ip,#value; orl ie,#0x80
            return vec![0xc2, sfr::IE + 7, operation, sfr::IP, random.byte(), 0x43, sfr::IE, 0x80];
        }
        4 => return vec![random.pick(&[0xe5, 0x25]), random.pick(&[sfr::PSW, sfr::SP])], // mov, add a,psw or sp
        // A pointer to RAM that is free, and an instruction that uses it.
        5 | 6 => {
            let mut code = vec![0x78 + (register & 1), random.below(COUNTERS.into()) as u8]; // mov ri,#pointer
            let operation = random
                .pick(&[0x06, 0x16, 0x26, 0x36, 0x46, 0x56, 0x66, 0x76, 0x86, 0x96, 0xa6, 0xc6, 0xd6, 0xe6, 0xf6]);
            code.push(operation + (register & 1));
            match operation {
                0x76 => code.push(random.operand()),
                0x86 | 0xa6 => code.push(direct(random)),
                _ => {}
            }
            return code;
        }
        7 | 8 => {
            let operation = random.pick(&[0xc2, 0xd2, 0xb2, 0x92, 0xa2, 0x72, 0x82, 0xa0, 0xb0, 0xc3, 0xd3, 0xb3]);
            return if operation & 0x0f == 3 { vec![operation] } else { vec![operation, bit(random)] };
        }
        _ => {}
    }
    // Something with A, a constant, a direct address or a register.
    let row = random.below(16) as u8;
    match row << 4 | random.pick(&[3, 4, 5, 8]) {
        opcode @ (0x03 | 0x13 | 0x23 | 0x33 | 0xa3 | 0x04 | 0x14 | 0x84 | 0xa4 | 0xc4 | 0xd4 | 0xe4 | 0xf4) => {
            vec![opcode]
        }
        opcode @ (0x24 | 0x34 | 0x44 | 0x54 | 0x64 | 0x74 | 0x94) => vec![opcode, random.operand()],
        0x43 => vec![0x43, direct(random), random.operand()],
        0x53 => vec![0x53, direct(random), random.operand()],
        0x73 => vec![0x63, direct(random), random.operand()],
        0x75 => vec![0x75, direct(random), random.operand()],
        0x85 => vec![0x85, direct(random), direct(random)],
        opcode @ (0x05 | 0x15 | 0x25 | 0x35 | 0x45 | 0x55 | 0x65 | 0x95 | 0xc5 | 0xe5 | 0xf5) => {
            vec![opcode, direct(random)]
        }
        0x78 => vec![0x78 + register, random.operand()],
        opcode @ (0x88 | 0xa8) => vec![opcode + register, direct(random)],
        0xb8 | 0xd8 => vec![0x00],
        opcode if opcode & 0x0f == 8 => vec![opcode + register],
        _ => vec![0x00],
    }
}

/// Appends the code of `parts`. `counter` is the first free place for the counter of a loop.
fn assemble(code: &mut Vec<u8>, parts: &[Part], functions: &[usize], counter: &mut u8) {
    // The body may be longer than a conditional jump reaches: it jumps over an `ljmp`.
    let jump = |code: &mut Vec<u8>| {
        code.extend([0x02, 0, 0]);
        code.len() - 2
    };
    let land = |code: &mut Vec<u8>, place: usize| {
        let here = (code.len() as u16).to_be_bytes();
        code[place..place + 2].copy_from_slice(&here);
    };
    for part in parts {
        match part {
            Part::Straight(instructions) => code.extend(instructions),
            Part::Unless(condition, body) => {
                code.extend(condition);
                code.extend([0x02, 0x80, 0x03]); // to the ljmp; else sjmp over it
                let end = jump(code);
                assemble(code, body, functions, counter);
                land(code, end);
            }
            Part::Loop(times, body) => {
                let place = *counter;
                if place >= STACK {
                    assemble(code, body, functions, counter);
                    continue;
                }
                *counter += 1;
                code.extend([0x75, place, *times]); // mov place,#times
                let [high, low] = (code.len() as u16).to_be_bytes();
                assemble(code, body, functions, counter);
                code.extend([0xd5, place, 0x02, 0x80, 0x03, 0x02, high, low]); // djnz place; sjmp over the ljmp back
            }
            Part::Keep(from, to, body) => {
                code.extend([0xc0, *from]);
                assemble(code, body, functions, counter);
                code.extend([0xd0, *to]);
            }
            Part::Call(function) => {
                let [high, low] = (functions[*function] as u16).to_be_bytes();
                code.extend([0x12, high, low]);
            }
        }
    }
}

fn count(parts: &[Part]) -> usize {
    parts.iter().map(|part| 1 + body(part).map_or(0, |body| count(body))).sum()
}

fn body(part: &Part) -> Option<&Vec<Part>> {
    match part {
        Part::Unless(_, body) | Part::Loop(_, body) | Part::Keep(_, _, body) => Some(body),
        Part::Straight(_) | Part::Call(_) => None,
    }
}

/// Takes away the parts with the numbers `range`, counted from `position` on. What was inside them and is not in the
/// range takes their place.
fn remove(parts: &mut Vec<Part>, range: std::ops::Range<usize>, position: &mut usize) {
    for mut part in std::mem::take(parts) {
        let keep = !range.contains(position);
        *position += 1;
        if let Part::Unless(_, body) | Part::Loop(_, body) | Part::Keep(_, _, body) = &mut part {
            remove(body, range.clone(), position);
            if !keep {
                parts.append(body);
            }
        }
        if keep {
            parts.push(part);
        }
    }
}
