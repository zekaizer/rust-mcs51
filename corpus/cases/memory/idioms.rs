// RUN: --cfg 't="1"' => 24 7e
// RUN: --cfg 't="2"' => d5 11 3c 3c
// RUN: --cfg 't="3"' => f0 05 34 c7 a7 3b 2a 80 ff ff 00 80
// RUN: --cfg 't="4"' => 33 5b 69 7c
// RUN: --cfg 't="5"' => 66 6f f7 f7
// RUN: --cfg 't="6"' => 05 a7 f0 00 ff ff
// RUN: --cfg 't="7"' => 86 74 00 40
// RUN: --cfg 't="8"' => 4c d5 06 0b 8e 06
// RUN: --cfg 't="9"' => f0 ff 0e 12 12 00 78 7a 0c 05 05 00 00 80 00 00
// RUN: --cfg 't="10"' => 33 37 34 32 38 20 37 36 35 35 33 35 20 37
// XFAIL: --cfg 't="11"' => 01 01 01 01 01 01 01 01 00 00 f0 05 34 92 a7 3b 78 56 01 01 01 01 01 01 01 01 00 00 7f 80 ff ff 00 80 01 00
// RUN: --cfg 't="12"' => c7 f9
// RUN: --cfg 't="13"' => 75 f3
// RUN: --cfg 't="14"' => a8 80
// RUN: --cfg 't="15"' => 3b ae a4 68 d0 7f fe 7f 00 36
// XFAIL: --cfg 't="16"' => f3 fc ef e6 f1 ff 5f 53 48 3f 27 00
//! Ordinary Rust idioms, one per `t`: references to locals, slices, iterators, `&mut self`, closures, `Option<&mut T>`.
//! The expected bytes come from the same source built for the host. Of the known failures, 11 needs the return of a pair
//! and 16 the division of signed bytes.
#![no_std]
#![no_main]
#![allow(static_mut_refs)]

#[cfg(t = "1")] // &mut u8 to a function
mod c {
    use io::*;
    #[inline(never)]
    fn inc(p: &mut u8) {
        *p = p.wrapping_add(inp(2));
    }
    pub fn run() {
        let mut x = inp(0);
        inc(&mut x);
        put(x);
    }
}

#[cfg(t = "2")] // iterator over a local array
mod c {
    use io::*;
    #[inline(never)]
    fn f(n: usize) -> u8 {
        let a: [u8; 8] = arr();
        let mut s = 0u8;
        for x in &a[..n & 7] {
            s = s.wrapping_mul(3).wrapping_add(*x);
        }
        s
    }
    pub fn run() {
        put(f(inp(3) as usize));
        put(f(7));
    }
}

#[cfg(t = "3")] // array returned by value
mod c {
    use io::*;
    #[inline(never)]
    fn f(k: u8) -> [u8; 6] {
        let mut a: [u8; 6] = arr();
        a[(k & 3) as usize] ^= 0x55;
        a
    }
    pub fn run() {
        for x in f(inp(4)) {
            put(x);
        }
    }
}

#[cfg(t = "4")] // slice parameter
mod c {
    use io::*;
    #[inline(never)]
    fn sum(a: &[u8]) -> u8 {
        a.iter().fold(0u8, |s, x| s.wrapping_mul(3).wrapping_add(*x))
    }
    pub fn run() {
        let a: [u8; 6] = arr();
        put(sum(&a));
        put(sum(&a[1..4]));
    }
}

#[cfg(t = "5")] // get_mut, Option<&mut T>
mod c {
    use io::*;
    #[inline(never)]
    fn f(k: u8) -> u8 {
        let mut a: [u8; 5] = arr();
        if let Some(x) = a.get_mut(k as usize) {
            *x = x.wrapping_add(9);
        }
        a[0] ^ a[1] ^ a[2] ^ a[4]
    }
    pub fn run() {
        put(f(inp(14) & 7));
        put(f(2));
    }
}

#[cfg(t = "6")] // insertion sort with swap
mod c {
    use io::*;
    #[inline(never)]
    fn f(k: u8) -> u8 {
        let mut a: [u8; 7] = arr();
        for i in 1..7 {
            let mut j = i;
            while j > 0 && a[j - 1] > a[j] {
                a.swap(j - 1, j);
                j -= 1;
            }
        }
        a[(k % 7) as usize]
    }
    pub fn run() {
        put(f(0));
        put(f(inp(14)));
        put(f(6));
    }
}

#[cfg(t = "7")] // zip and enumerate over two local arrays
mod c {
    use io::*;
    #[inline(never)]
    fn f() -> u16 {
        let a: [u8; 5] = arr();
        let mut b = [0u8; 5];
        for (i, x) in b.iter_mut().enumerate() {
            *x = inp(5 + i as u8);
        }
        a.iter()
            .zip(b.iter())
            .map(|(x, y)| *x as u16 * *y as u16)
            .fold(0, |s, v| s.wrapping_add(v))
    }
    pub fn run() {
        put16(f());
    }
}

#[cfg(t = "8")] // methods with &mut self on a local value
mod c {
    use io::*;
    struct Crc {
        v: u16,
        n: u8,
    }
    impl Crc {
        #[inline(never)]
        fn add(&mut self, b: u8) {
            self.v ^= b as u16;
            for _ in 0..8 {
                self.v = if self.v & 1 != 0 {
                    (self.v >> 1) ^ 0xA001
                } else {
                    self.v >> 1
                };
            }
            self.n += 1;
        }
    }
    pub fn run() {
        let mut c = Crc { v: 0xFFFF, n: 0 };
        for i in 0..6 {
            c.add(inp(i));
        }
        put16(c.v);
        put(c.n);
    }
}

#[cfg(t = "9")] // state in a static, enum match, no reference to a local
mod c {
    use io::*;
    #[derive(Clone, Copy, PartialEq)]
    enum St {
        Idle,
        Arm(u8),
        Fire { n: u8, x: u16 },
    }
    static mut S: St = St::Idle;
    #[inline(never)]
    fn step(e: u8) -> u8 {
        unsafe {
            S = match S {
                St::Idle => St::Arm(e),
                St::Arm(k) if k & 1 == 0 => St::Fire { n: k, x: e as u16 * 3 },
                St::Arm(_) => St::Idle,
                St::Fire { n: 0, .. } => St::Idle,
                St::Fire { n, x } => St::Fire { n: n >> 3, x: x + 1 },
            };
            match S {
                St::Idle => 0,
                St::Arm(k) => k,
                St::Fire { n, x } => n ^ x as u8,
            }
        }
    }
    pub fn run() {
        for i in 0..8 {
            put(step(inp(i)));
        }
    }
}

#[cfg(t = "10")] // decimal digits through a local buffer, rev()
mod c {
    use io::*;
    #[inline(never)]
    fn dec(mut v: u16) {
        let mut b = [0u8; 5];
        let mut n = 0;
        loop {
            b[n] = b'0' + (v % 10) as u8;
            n += 1;
            v /= 10;
            if v == 0 {
                break;
            }
        }
        for x in b[..n].iter().rev() {
            put(*x);
        }
    }
    pub fn run() {
        dec(in16(2));
        put(b' ');
        dec(7);
    }
}

#[cfg(t = "11")] // ring buffer in a static with &mut self methods
mod c {
    use io::*;
    struct Ring {
        b: [u8; 8],
        r: u8,
        w: u8,
    }
    impl Ring {
        #[inline(never)]
        fn push(&mut self, v: u8) -> bool {
            if self.w.wrapping_sub(self.r) >= 8 {
                return false;
            }
            self.b[(self.w & 7) as usize] = v;
            self.w = self.w.wrapping_add(1);
            true
        }
        #[inline(never)]
        fn pop(&mut self) -> Option<u8> {
            if self.r == self.w {
                return None;
            }
            let v = self.b[(self.r & 7) as usize];
            self.r = self.r.wrapping_add(1);
            Some(v)
        }
    }
    static mut R: Ring = Ring { b: [0; 8], r: 0, w: 0 };
    pub fn run() {
        let r = unsafe { &mut R };
        for i in 0..10 {
            put(r.push(inp(i)) as u8);
        }
        while let Some(v) = r.pop() {
            put(v);
        }
    }
}

#[cfg(t = "12")] // mem::swap of local arrays by condition
mod c {
    use io::*;
    #[inline(never)]
    fn f() -> u8 {
        let mut a: [u8; 6] = arr();
        let mut b = [1u8, 2, 3, 4, 5, 6];
        if inp(1) & 1 == 1 {
            core::mem::swap(&mut a, &mut b);
        }
        a[(inp(14) & 3) as usize].wrapping_sub(b[5])
    }
    pub fn run() {
        put(f());
    }
}

#[cfg(t = "13")] // closure that captures a local by &mut
mod c {
    use io::*;
    #[inline(never)]
    fn each(f: &mut dyn FnMut(u8)) {
        for i in 0..5 {
            f(inp(i));
        }
    }
    pub fn run() {
        let mut s = 0u8;
        each(&mut |v| s = s.rotate_left(1) ^ v);
        put(s);
    }
}

#[cfg(t = "14")] // the larger of two locals by reference
mod c {
    use io::*;
    #[inline(never)]
    fn f() -> u8 {
        let a: [u8; 3] = arr();
        let b = [inp(3), inp(4), inp(5)];
        let m = if a[1] > b[1] { &a } else { &b };
        m[(inp(14) & 1) as usize].wrapping_add(1)
    }
    pub fn run() {
        put(f());
    }
}

#[cfg(t = "15")] // parse a big-endian header from a fixed XDATA buffer, no locals by address
mod c {
    use io::*;
    #[inline(never)]
    fn field(off: u8) -> u32 {
        (inp(off) as u32) << 24 | (inp(off + 1) as u32) << 16 | (inp(off + 2) as u32) << 8 | inp(off + 3) as u32
    }
    pub fn run() {
        let v = field(2).wrapping_add(field(8));
        put16(v as u16);
        put16((v >> 16) as u16);
        put((v % 251) as u8);
    }
}

#[cfg(t = "16")] // i8 arithmetic: signal level average as in a receiver
mod c {
    use io::*;
    #[inline(never)]
    fn avg(old: i8, new: i8) -> i8 {
        ((old as i16 * 7 + new as i16) / 8) as i8
    }
    #[inline(never)]
    fn div(a: i8, b: i8) -> i8 {
        if b == 0 { 0 } else { a.wrapping_div(b) }
    }
    pub fn run() {
        let mut r = inp(0) as i8;
        for i in 1..6 {
            r = avg(r, inp(i) as i8);
            put(r as u8);
        }
        put(div(inp(3) as i8, inp(5) as i8 | 1) as u8);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    c::run()
}
