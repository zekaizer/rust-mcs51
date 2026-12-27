/// Numbers that depend on nothing but the seed (SplitMix64).
#[derive(Clone)]
pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Random {
        Random(seed)
    }

    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number below `end`.
    pub fn below(&mut self, end: usize) -> usize {
        (self.next() % end as u64) as usize
    }

    pub fn byte(&mut self) -> u8 {
        self.next() as u8
    }

    /// Whether something happens that does so once in `n` times.
    pub fn once_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }

    pub fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len())]
    }

    /// An operand: a value at which carries, signs and decimal digits turn over as often as any value.
    pub fn operand(&mut self) -> u8 {
        const CORNERS: [u8; 16] =
            [0x00, 0x01, 0x02, 0x06, 0x09, 0x0a, 0x0f, 0x10, 0x60, 0x66, 0x7f, 0x80, 0x99, 0x9a, 0xfe, 0xff];
        if self.once_in(2) { self.pick(&CORNERS) } else { self.byte() }
    }
}
