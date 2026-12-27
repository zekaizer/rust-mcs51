//! Waiting for a number of machine cycles.
//!
//! ```
//! use mcs51::delay;
//!
//! delay::cycles::<50>();
//! ```
//!
//! The numbers are those of a core with 12 clocks per machine cycle, on which `nop` takes one cycle and `djnz` two: at
//! 12 MHz a machine cycle is 1 µs. A core with another timing executes the same instructions and needs its own factor.

use crate::raw;

/// The loop, or none, and the `nop`s that take a number of machine cycles.
#[derive(Clone, Copy)]
struct Plan {
    /// 0 to 3 nested loops.
    loops: u8,
    /// How often the innermost loop runs. Its bytes, from the lowest, are the first values of the loop counters.
    count: u32,
    nops: u8,
}

/// The cycles of a loop, as `rt/mcs51/intrinsics.ll` states them.
const fn loop_cycles(loops: u8, count: u32) -> u64 {
    let m = count as u64;
    match loops {
        0 => 0,
        1 => 1 + 2 * m,
        2 => 2 + 2 * m + 2 * m.div_ceil(0x100),
        _ => 3 + 2 * m + 2 * m.div_ceil(0x100) + 3 * m.div_ceil(0x1_0000),
    }
}

/// The shortest code that takes exactly `cycles`.
const fn plan(cycles: u32) -> Plan {
    let wanted = cycles as u64;
    // Four `nop`s are as long as the smallest loop.
    let loops = if wanted < 5 {
        0
    } else if wanted <= loop_cycles(1, 0x100) + 3 {
        1
    } else if wanted <= loop_cycles(2, 0x1_0000) + 4 {
        2
    } else {
        3
    };
    let limit: u32 = match loops {
        0 => 0,
        1 => 0x100,
        2 => 0x1_0000,
        _ => 0x100_0000,
    };
    assert!(wanted <= loop_cycles(3, 0x100_0000), "too many cycles for one delay: repeat a shorter one");
    let (mut low, mut high) = (0, limit);
    while low < high {
        let middle = (low + high).div_ceil(2);
        if loop_cycles(loops, middle) <= wanted {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    Plan { loops, count: low, nops: (wanted - loop_cycles(loops, low)) as u8 }
}

#[inline(always)]
fn run(plan: Plan) {
    // A counter that starts at 0 runs 256 times, so the higher ones count from 1.
    let n = plan.count.wrapping_sub(1);
    let (low, middle, high) = (plan.count as u8, ((n >> 8) as u8).wrapping_add(1), ((n >> 16) as u8).wrapping_add(1));
    match plan.loops {
        0 => {}
        1 => raw::delay8(low),
        2 => raw::delay16(low, middle),
        _ => raw::delay24(low, middle, high),
    }
    // Written out, because a loop could stay in the program.
    let nop_if = |more: bool| {
        if more {
            raw::nop()
        }
    };
    nop_if(plan.nops > 0);
    nop_if(plan.nops > 1);
    nop_if(plan.nops > 2);
    nop_if(plan.nops > 3);
    nop_if(plan.nops > 4);
    nop_if(plan.nops > 5);
}

/// Takes exactly `N` machine cycles, up to 33,686,275. Interrupts make it longer.
///
/// The code around it adds its own time: to space two writes to a port by 10 cycles, put `cycles::<8>()` between them,
/// because the write itself takes 2.
#[inline(always)]
pub fn cycles<const N: u32>() {
    run(const { plan(N) });
}

/// Delays in milliseconds for a chip that runs `CYCLES` machine cycles per second.
///
/// ```
/// use mcs51::delay::Delay;
///
/// /// 11.0592 MHz, 12 clocks per machine cycle
/// const DELAY: Delay<921_600> = Delay;
/// DELAY.ms(1);
/// ```
///
/// With the feature `embedded-hal` it is a `DelayNs`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Delay<const CYCLES: u32>;

impl<const CYCLES: u32> Delay<CYCLES> {
    /// Waits at least `n` milliseconds; the loop adds about ten machine cycles to each.
    pub fn ms(self, n: u16) {
        for _ in 0..n {
            run(const { plan(CYCLES.div_ceil(1000)) });
        }
    }
}

/// Waits at least the time asked for. Times are rounded up to 100 µs, and counting them takes about 30 machine cycles
/// each; use [`cycles`] for short ones.
#[cfg(feature = "embedded-hal")]
impl<const CYCLES: u32> embedded_hal::delay::DelayNs for Delay<CYCLES> {
    fn delay_ns(&mut self, ns: u32) {
        self.delay_us(ns.div_ceil(1000));
    }

    fn delay_us(&mut self, us: u32) {
        let mut left = us;
        while left > 1000 {
            self.ms(1);
            left -= 1000;
        }
        let mut left = left as u16;
        while left > 0 {
            run(const { plan(CYCLES.div_ceil(10_000)) });
            left = left.saturating_sub(100);
        }
    }

    fn delay_ms(&mut self, ms: u32) {
        let mut left = ms;
        while left > 0 {
            let part = left.min(u16::MAX as u32) as u16;
            self.ms(part);
            left -= part as u32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_take_the_cycles_asked_for() {
        let near = |n: u32| n.saturating_sub(600)..n + 600;
        let edges = near(131_586).chain(near(196_000)).chain(near(1_000_000)).chain(33_685_000..=33_686_275);
        for n in (0..70_000).chain(edges) {
            let p = plan(n);
            assert_eq!(loop_cycles(p.loops, p.count) + p.nops as u64, n as u64, "{n}");
            assert!(p.nops <= 6 && (p.loops == 0) == (p.count == 0), "{n}: {} nops", p.nops);
        }
    }

    #[test]
    #[should_panic = "too many cycles"]
    fn a_delay_has_a_limit() {
        plan(33_686_276);
    }
}
