// The options of cargo's profiles dev and release, and variants of them, give programs that do the same.
// RUN: -Copt-level=0 -Cdebuginfo=2 -Cdebug-assertions=on -Coverflow-checks=on => 72 01 63 6f 1e 02 01 7e 02 1a e5 da 01 02
// RUN: -Copt-level=0 -Cdebuginfo=2 -Cdebug-assertions=on -Cdwarf-version=5 => 72 01 63 6f 1e 02 01 7e 02 1a e5 da 01 02
// RUN: -Copt-level=0 -Cdebuginfo=line-tables-only -Ccodegen-units=16 => 72 01 63 6f 1e 02 01 7e 02 1a e5 da 01 02
// RUN: -Copt-level=1 -Cdebuginfo=2 => 72 01 63 6f 1e 02 01 7e 02 1a e5 da 01 02
// RUN: -Copt-level=3 -Cdebuginfo=1 => 72 01 63 6f 1e 02 01 7e 02 1a e5 da 01 02
// RUN: -Copt-level=z -Cdebuginfo=2 => 72 01 63 6f 1e 02 01 7e 02 1a e5 da 01 02
#![no_std]
#![no_main]
use io::*;

struct Ring {
    slots: [u8; 4],
    next: u8,
}

impl Ring {
    fn push(&mut self, value: u8) {
        self.slots[self.next as usize] = value;
        self.next = (self.next + 1) % 4;
    }

    #[inline(never)]
    fn sum(&self) -> u16 {
        self.slots.iter().map(|&s| s as u16).sum()
    }
}

#[inline(never)]
fn scale(value: u32, by: u32) -> u32 {
    if by == 0 { panic!("scale by zero") }
    value / by
}

static mut RING: Ring = Ring { slots: [0; 4], next: 0 };

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    let ring = unsafe { &mut *&raw mut RING };
    for i in 0..5 {
        ring.push(inp(i));
    }
    put16(ring.sum());
    let word = u32::from_le_bytes([inp(0), inp(1), inp(2), inp(3)]);
    let part = scale(word, inp(5) as u32 + 10);
    put16(part as u16);
    put16((part >> 16) as u16);
    put(ring.next);
}
