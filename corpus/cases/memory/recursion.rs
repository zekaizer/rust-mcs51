// RUN: --cfg 't="own"' => e0 0a 34 92 4c fe 80 ff fe c4
// RUN: --cfg 't="shared"' => 00 05 07 12 34 34 3b 56 78 92 a7 f0 00 00 00 01 7f 80 80 80 fd ff ff ff
// RUN: --cfg 't="iterative"' => 11 00 0e 00 5d 00 93 6a fe 00 81 00 fe 00 fe 00
// RUN(idata): --cfg 't="both"' => a8 a3
// REJECT(xdata): --cfg 't="both"' => recursion::c::walk' can be active more than once (it can call itself)
//! Locals of functions that can be active more than once: each call has its own.
//! The expected bytes come from the same source built for the host.
#![no_std]
#![no_main]

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    c::run()
}

#[cfg(t = "own")] // the callee only gets locals of recursive functions
mod c {
    use io::*;
    #[inline(never)]
    fn fill(a: &mut [u8; 3], x: u8) {
        for (i, b) in a.iter_mut().enumerate() {
            *b = x.wrapping_mul(i as u8 + 1);
        }
    }
    #[inline(never)]
    fn walk(n: u8) -> u8 {
        let mut a = [0; 3];
        fill(&mut a, inp(n));
        let below = if n > 0 { walk(n - 1) } else { 1 };
        put(a[(below & 1) as usize]);
        below.wrapping_mul(3) ^ a[2]
    }
    pub fn run() {
        put(walk(3));
    }
}

#[cfg(t = "shared")] // quicksort of a buffer that the recursion does not own
mod c {
    use io::*;
    #[inline(never)]
    fn sort(a: &mut [u8]) {
        if a.len() < 2 {
            return;
        }
        let last = a.len() - 1;
        let mut k = 0;
        for i in 0..last {
            if a[i] < a[last] {
                a.swap(i, k);
                k += 1;
            }
        }
        a.swap(k, last);
        let (low, high) = a.split_at_mut(k);
        sort(low);
        sort(&mut high[1..]);
    }
    pub fn run() {
        let mut a: [u8; 12] = arr();
        sort(&mut a);
        for x in a {
            put(x);
        }
    }
}

#[cfg(t = "iterative")] // buffers of functions that are never active together share their place, not their content
mod c {
    use io::*;
    #[inline(never)]
    fn a(x: u8) -> u8 {
        let mut b = [x; 5];
        b[(x & 3) as usize] = 1;
        b[4] ^= c(&b);
        b[(x & 1) as usize] ^ b[4]
    }
    #[inline(never)]
    fn b(x: u8) -> u8 {
        let mut b = [x ^ 0xff; 7];
        b[(x & 3) as usize] = c(&[x, 1, 2, 3, 4]);
        b[2] ^ b[6]
    }
    #[inline(never)]
    fn c(a: &[u8; 5]) -> u8 {
        let mut r = *a;
        r.reverse();
        r[(a[1] & 3) as usize].wrapping_add(r[0])
    }
    pub fn run() {
        for i in 0..4 {
            put(a(inp(i)));
            put(b(inp(i)));
        }
    }
}

#[cfg(t = "both")] // one function gets the locals of a recursive function and those of others
mod c {
    use io::*;
    struct List<'a>(u8, Option<&'a List<'a>>);
    #[inline(never)]
    fn sum(l: &List) -> u8 {
        let mut s = l.0;
        let mut at = l.1;
        while let Some(l) = at {
            s = s.wrapping_mul(3).wrapping_add(l.0);
            at = l.1;
        }
        s
    }
    #[inline(never)]
    fn walk(n: u8, l: &List) -> u8 {
        let here = List(inp(n), Some(l));
        if n == 0 { sum(&here) } else { walk(n - 1, &here) }
    }
    pub fn run() {
        put(walk(3, &List(inp(4), None)));
    }
}
