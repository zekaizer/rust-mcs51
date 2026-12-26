// RUN: --cfg 't="call"' => c3 2f 8a 10 2f 8a
// RUN: --cfg 't="branch"' => 01 02 03 03 f0 05 34 92 a7 05 7f 80 ff ff 00 05 01 02 03 03
// RUN: --cfg 't="dynamic"' => f3 e0 f8 15 2c 24 be 82 34 3d 6f bd 90 bc ef bb ef ff
// RUN: --cfg 't="mutual"' => 7d 1f 8d 16 f7 1f 78 16
// RUN: --cfg 't="pointer"' => 03 25 7a 16 25 16
// RUN: --cfg 't="behind"' => 05 03 34 04 80 03 ff 04
// RUN: --cfg 't="empty"' => 0a 77 77 0a 77 77
// RUN: --cfg 't="returned"' => 6f 6e f0 69 64 6c 65 05 6f 66 66 34 6f 66 66 7f 69 64 6c 65 80 6f 6e ff
// RUN: --cfg 't="packed"' => fe ff 3b 7b 5e d4 e1 32 00 47 f6 2c 01 a7 00 a7 00 fe ff 80 ab 7e 06 e7 2c fe 07 e8 2c 01 00 00 00 00
// REJECT: --cfg 't="kept"' => constant 'mixed::c::TABLE'
// REJECT: --cfg 't="text"' => ("off")
// REJECT: --cfg 't="written"' => writes to constant
//! Constants stay in CODE. Where they meet RAM in one function, the program works when the control flow tells the two
//! apart, and does not link when only the address could.
//! The expected bytes come from the same source built for the host. The known failures need the return of a pair.
#![no_std]
#![no_main]
#![allow(static_mut_refs)]

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    c::run()
}

#[cfg(t = "call")] // one function gets a constant from one caller and a buffer from another
mod c {
    use io::*;
    static TABLE: [u8; 4] = [1, 2, 3, 4];
    #[inline(never)]
    fn sum(a: &[u8]) -> u8 {
        a.iter().fold(7u8, |s, x| s.wrapping_mul(3) ^ x)
    }
    pub fn run() {
        let a: [u8; 5] = arr();
        put(sum(&a));
        put(sum(&TABLE));
        put(sum(b"text"));
    }
}

#[cfg(t = "branch")] // an optimizer merges the two calls into one
mod c {
    use io::*;
    static TABLE: [u8; 3] = [1, 2, 3];
    #[inline(never)]
    fn send(a: &[u8]) {
        for x in a {
            put(*x);
        }
        put(a.len() as u8);
    }
    pub fn run() {
        let a: [u8; 5] = arr();
        for k in 0..2 {
            if inp(k) & 1 == 0 {
                send(&TABLE);
            } else {
                send(&a);
            }
        }
    }
}

#[cfg(t = "dynamic")] // trait objects: tables of functions in CODE, data in RAM
mod c {
    use io::*;
    trait Step {
        fn step(&mut self, x: u8) -> u8;
    }
    struct Sum(u8);
    struct Last<'a>(&'a mut u8, u8);
    impl Step for Sum {
        fn step(&mut self, x: u8) -> u8 {
            self.0 = self.0.wrapping_add(x);
            self.0
        }
    }
    impl Step for Last<'_> {
        fn step(&mut self, x: u8) -> u8 {
            *self.0 = self.1;
            self.1 = x;
            self.1 ^ 0x10
        }
    }
    static mut SUM: Sum = Sum(3);
    pub fn run() {
        let mut out = 0;
        let mut last = Last(&mut out, 1);
        // SAFETY: run is not entered twice.
        let mut steps: [&mut dyn Step; 2] = unsafe { [&mut SUM, &mut last] };
        for x in arr::<4>() {
            for s in steps.iter_mut() {
                put(s.step(x));
            }
        }
        put(out);
    }
}

#[cfg(t = "mutual")] // two functions that call each other get both memories
mod c {
    use io::*;
    static TABLE: [u8; 5] = [9, 8, 7, 6, 5];
    #[inline(never)]
    fn even(a: &[u8]) -> u8 {
        match a {
            [x, rest @ ..] => odd(rest).wrapping_add(*x),
            [] => 1,
        }
    }
    #[inline(never)]
    fn odd(a: &[u8]) -> u8 {
        match a {
            [x, rest @ ..] => even(rest).wrapping_mul(2) ^ *x,
            [] => 2,
        }
    }
    pub fn run() {
        let a: [u8; 4] = arr();
        put(even(&a));
        put(even(&TABLE));
        put(odd(&a[1..]));
        put(odd(&TABLE[1..]));
    }
}

#[cfg(t = "pointer")] // a function that is called through a pointer as well
mod c {
    use io::*;
    static TABLE: [u8; 4] = [1, 2, 3, 4];
    #[inline(never)]
    fn sum(a: &[u8; 4]) -> u8 {
        a.iter().fold(1u8, |s, x| s.wrapping_mul(5) ^ x)
    }
    #[inline(never)]
    fn count(a: &[u8; 4]) -> u8 {
        a.iter().filter(|x| **x & 1 == 0).count() as u8
    }
    static mut HOOK: fn(&[u8; 4]) -> u8 = sum;
    pub fn run() {
        let a = arr();
        // SAFETY: nothing else runs.
        unsafe {
            HOOK = if inp(3) == 0x92 { count } else { sum };
            put(HOOK(&a));
        }
        put(sum(&TABLE));
        put(sum(&a));
    }
}

#[cfg(t = "behind")] // the memories differ behind a second pointer
mod c {
    use io::*;
    static TABLE: [u8; 4] = [1, 2, 3, 4];
    struct Reader<'a> {
        from: &'a [u8],
        at: u8,
    }
    impl Reader<'_> {
        #[inline(never)]
        fn next(&mut self) -> Option<u8> {
            let x = self.from.get(self.at as usize)?;
            self.at += 1;
            Some(*x)
        }
    }
    pub fn run() {
        let a: [u8; 3] = arr();
        let mut r = Reader { from: &a, at: 1 };
        let mut t = Reader { from: &TABLE, at: 2 };
        while let Some(x) = r.next() {
            put(x);
            put(t.next().unwrap_or(0xee));
        }
    }
}

#[cfg(t = "empty")] // the address of an empty slice is neither memory
mod c {
    use io::*;
    static TABLE: [u8; 4] = [1, 2, 3, 4];
    #[inline(never)]
    fn pick(k: u8) -> &'static [u8] {
        if k & 0x10 != 0 { &TABLE } else { &[] }
    }
    #[inline(never)]
    fn last(a: Option<&[u8]>) -> u8 {
        a.and_then(|a| a.last()).copied().unwrap_or(0x77)
    }
    pub fn run() {
        put(pick(inp(0)).iter().sum());
        put(last(Some(pick(inp(1)))));
        put(last(None));
    }
}

#[cfg(t = "returned")] // a constant comes back through a pair
mod c {
    use io::*;
    static NAMES: [&[u8]; 3] = [b"on", b"off", b"idle"];
    #[inline(never)]
    fn name(k: u8, buffer: &mut [u8; 4]) -> &[u8] {
        buffer[0] = k;
        NAMES[(k % 3) as usize]
    }
    pub fn run() {
        let mut b = [0; 4];
        for k in 0..3 {
            for x in name(inp(k), &mut b) {
                put(*x);
            }
            put(b[0]);
        }
    }
}

#[cfg(t = "kept")] // one variable holds either, across a loop
mod c {
    use io::*;
    static TABLE: [u8; 3] = [1, 2, 3];
    #[inline(never)]
    fn step(x: u8) {
        put(x);
    }
    pub fn run() {
        let a: [u8; 3] = arr();
        let s = if inp(4) & 1 == 0 { &TABLE } else { &a };
        for x in s {
            step(*x);
        }
    }
}

#[cfg(t = "text")] // the message shows a string by its text
mod c {
    use io::*;
    static mut NAME: &str = "off";
    #[inline(never)]
    fn print() {
        // SAFETY: nothing else runs.
        for x in unsafe { NAME }.bytes() {
            put(x);
        }
    }
    pub fn run() {
        print();
        let a: [u8; 3] = arr();
        // SAFETY: print ends before `a` does; ASCII only.
        unsafe { NAME = core::mem::transmute(core::str::from_utf8_unchecked(&a)) };
        print();
    }
}

#[cfg(t = "written")]
mod c {
    use io::*;
    static TABLE: [u8; 3] = [1, 2, 3];
    #[inline(never)]
    fn set(p: *mut u8, x: u8) {
        unsafe { p.write_volatile(x) }
    }
    pub fn run() {
        set(TABLE.as_ptr().cast_mut(), inp(0));
        put(TABLE[inp(1) as usize & 1]);
    }
}

#[cfg(t = "packed")] // pointers to a constant and to RAM lie side by side, and an optimizer copies them as one number
mod c {
    use io::*;
    static TABLE: [i16; 4] = [300, -2, 7, 1000];
    struct Job<'a> {
        from: &'a [i16; 4],
        to: &'a mut [u8; 4],
        last: Option<(&'static i16, &'a u8)>,
    }
    #[inline(never)]
    fn work(jobs: &mut [Option<Job>; 2], k: u8) {
        for job in jobs.iter_mut().filter_map(Option::take) {
            for (x, t) in job.to.iter_mut().zip(job.from.iter()) {
                *x = x.wrapping_add(*t as u8 ^ k);
            }
            if let Some((t, x)) = job.last {
                put16(*t as u16);
                put(*x);
            }
        }
    }
    pub fn run() {
        let k = inp(4);
        let other = inp(5);
        let mut v = [inp(0), inp(1), inp(2), inp(3)];
        let mut w = [k; 4];
        work(
            &mut [
                Some(Job { from: &TABLE, to: &mut v, last: None }),
                Some(Job { from: &TABLE, to: &mut w, last: Some((&TABLE[1], &other)) }),
            ],
            k,
        );
        v.iter().chain(&w).for_each(|&x| put(x));
        for x in TABLE.chunks(3).flat_map(|c| [c[0], k as i16]).filter(|x| x % 3 != 1) {
            put16(x as u16);
        }
    }
}
