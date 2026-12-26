// RUN(xdata): --cfg 't="constant"' => f0 05 51 11 7f 80 51 11
// RUN(xdata): --cfg 't="dynamic"' => 19 24 47 57 e0 95
// RUN: --cfg 't="medium"' => 4d 5d e0 02 57 d8 4d 02
// RUN(xdata): --cfg 't="split"' => f0 05 86 7f 02 12 7f 80 86 7f 02 3f
// RUN(xdata): --cfg 't="copy"' => f0 f1 05 35 34 00 00 00 7f 7e 80 fe ff 00 00 00
// RUN(xdata): --cfg 't="fields"' => f0 05 c4 97 30 91 02 01 a7 3b 05 34 3b 92 92 7f 80 80 7f fb fc 02 01 00 80 80 ff 80 ff ff
// RUN(xdata): --cfg 't="returned"' => f0 0f f1 f0 05 fa 06 05 7f 80 80 7f 80 7f 81 80
// RUN(xdata): --cfg 't="swap"' => 05 05 09 05 f0 07 f0 f0 80 80 09 80 7f 07 7f 7f
// RUN(xdata): --cfg 't="option"' => f0 00 78 56 34 12 ee 34 00 78 56 34 12 7f 00 78 56 34 12 ee ff 00 78 56 34 12
// REJECT(idata): --cfg 't="constant"' => an object in internal RAM can have 128
//! Locals that are larger than an offset of eight bits reaches.
#![no_std]
#![no_main]

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    c::run()
}

#[cfg(t = "constant")]
mod c {
    use io::*;
    #[inline(never)]
    fn set(b: &mut [u8; 300], i: u16, x: u8) {
        b[i as usize] ^= x;
    }
    pub fn run() {
        let mut b = [0x11u8; 300];
        b[290] = inp(0);
        b[34] = inp(1);
        set(&mut b, 3, 0x40);
        put(b[290]);
        put(b[34]);
        put(b[3]);
        put(b[259]);
    }
}

#[cfg(t = "dynamic")]
mod c {
    use io::*;
    pub fn run() {
        let mut b = [0u8; 300];
        let mut i = 0u16;
        while i < 300 {
            b[i as usize] = (i as u8) ^ ((i >> 8) as u8).wrapping_mul(0x55) ^ inp(2);
            i += 1;
        }
        put(b[(inp(1) as u16 + 40) as usize]);
        put(b[(inp(0) & 31) as usize]);
        put(b.iter().fold(0u8, |a, x| a.rotate_left(1) ^ x));
    }
}

#[cfg(t = "medium")]
mod c {
    use io::*;
    #[inline(never)]
    fn mix(b: &mut [u8]) {
        for i in 1..b.len() {
            b[i] = b[i].wrapping_add(b[i - 1]);
        }
    }
    pub fn run() {
        let mut b = [1u8; 90];
        b[89] = inp(0);
        b[50] = inp(1);
        let mut c = [2u8; 80];
        c[79] = inp(3);
        mix(&mut b);
        mix(&mut c[40..]);
        put(b[89]);
        put(b[88]);
        put(c[79]);
        put(c[39]);
    }
}

#[cfg(t = "split")] // a struct with a field behind a large one
mod c {
    use io::*;
    struct Packet {
        head: u8,
        body: [u8; 260],
        check: u16,
        end: u8,
    }
    #[inline(never)]
    fn fill(p: &mut Packet) {
        for (i, b) in p.body.iter_mut().enumerate() {
            *b = i as u8;
        }
        p.check = p.body.iter().map(|&x| x as u16).sum();
    }
    pub fn run() {
        let mut p = Packet { head: inp(0), body: [0; 260], check: 0, end: inp(1) };
        fill(&mut p);
        put(p.head);
        put(p.end);
        put16(p.check);
        put(p.body[258]);
        put(p.body[(inp(3) & 63) as usize]);
    }
}

#[cfg(t = "copy")]
mod c {
    use io::*;
    pub fn run() {
        let mut a = [0u8; 400];
        a[130] = inp(0);
        a[250] = inp(1);
        a[399] = inp(2);
        let mut b = a;
        b[131] = a[130] ^ 1;
        b[300] = a[399] ^ 1;
        a = b;
        for i in [130usize, 131, 250, 300, 399, 143, 6, 44] {
            put(a[i]);
        }
    }
}

#[cfg(t = "fields")]
mod c {
    use io::*;
    #[derive(Clone, Copy)]
    struct S {
        a: u16,
        body: [u16; 100],
        b: u16,
        more: [u8; 200],
        c: u32,
    }
    pub fn run() {
        let mut s = S { a: in16(0), body: [in16(1); 100], b: in16(2), more: [inp(3); 200], c: 0x01020304 };
        s.body[70] = in16(4);
        s.more[150] = inp(5);
        let mut t = s;
        t.b ^= s.a;
        t.c ^= s.b as u32;
        if inp(0) == 0 {
            t = s;
        }
        put16(t.a);
        put16(t.b);
        put16(t.c as u16);
        put16((t.c >> 16) as u16);
        put16(t.body[70]);
        put16(t.body[99]);
        put(t.more[150]);
        put(t.more[199]);
        put(t.more[0]);
    }
}

#[cfg(t = "returned")]
mod c {
    use io::*;
    #[inline(never)]
    fn make(seed: u8) -> [u8; 280] {
        let mut a = [seed; 280];
        a[140] ^= 0xff;
        a[279] = seed.wrapping_add(1);
        a
    }
    pub fn run() {
        let a = make(inp(0));
        let b = make(inp(1));
        for x in [a[0], a[140], a[279], a[23], b[0], b[140], b[279], b[12]] {
            put(x);
        }
    }
}

#[cfg(t = "swap")]
mod c {
    use io::*;
    pub fn run() {
        let mut a = [inp(0); 270];
        let mut b = [inp(1); 270];
        a[200] = 7;
        b[269] = 9;
        core::mem::swap(&mut a, &mut b);
        for x in [a[0], a[200], a[269], a[13], b[0], b[200], b[269], b[13]] {
            put(x);
        }
    }
}

#[cfg(t = "option")]
mod c {
    use io::*;
    #[inline(never)]
    fn find(k: u8) -> Option<[u16; 130]> {
        let mut a = [k as u16; 130];
        a[129] = 0x1234;
        a[70] = 0x5678;
        (k != 0).then_some(a)
    }
    pub fn run() {
        for k in [inp(0), 0, inp(2)] {
            match find(k) {
                Some(a) => {
                    put16(a[0]);
                    put16(a[70]);
                    put16(a[129]);
                }
                None => put(0xee),
            }
        }
    }
}
