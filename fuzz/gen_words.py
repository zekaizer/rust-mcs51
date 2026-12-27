#!/usr/bin/env python3
"""Random LLVM IR that uses the two bytes of a word apart: swaps, shifts by eight bits, constants of which one byte is 0 or 255,
bytes that make a word, and words that are loaded and stored whole.

    gen_words.py SEED     a program like those of gen_ir.py, which says the rest
"""
import sys

import gen_ir


class Program(gen_ir.Program):
    def width(self, limit=128):
        return self.r.choice([8, 16, 16, 16, 32])

    def const(self, w):
        if w == 1:
            return super().const(w)
        low, high = (self.r.choice([0, 0, 255, self.r.randrange(256)]) for _ in range(2))
        return str(high << 8 & (1 << w) - 1 | low)

    def val(self, w, const=.12):
        """Often the last value of this width, so that few are dead."""
        same = [x for x, t in self.vals if t == f'i{w}']
        return same[-1] if same and self.p(.5) else super().val(w, const)

    def amount(self, w):
        return '8' if w == 16 and self.p(.6) else super().amount(w)

    def op(self, depth=1):
        k = self.pick(('arith', 2), ('bits', 5), ('shift', 4), ('cast', 3), ('select', 1), ('memory', 5), ('swap', 5), ('word', 4),
                      ('store', 4))
        getattr(self, 'op_' + k)()

    def op_swap(self):
        w = self.r.choice([16, 16, 16, 32])
        self.intrinsic(f'llvm.bswap.i{w}', f'i{w}', f'i{w} {self.val(w, 0)}')

    def op_word(self):
        high, low = [self.new('i16', f'zext i8 {self.val(8, 0)} to i16') for _ in range(2)]
        high = self.new('i16', f'shl i16 {high}, 8')
        self.new('i16', f'{self.r.choice(["or", "add", "xor"])} i16 {high}, {low if self.p(.7) else self.const(8)}')

    def op_store(self):
        """A word to a variable whose memory is named, and one of its bytes back."""
        space, volatile = self.r.choice([1, 2, 4, 4]), self.r.choice(['', 'volatile '])
        g, ty = f'@w{space}', f'ptr addrspace({space})'
        self.declared[g] = f'{g} = internal addrspace({space}) global i16 0'
        self.emit(f'store {volatile}i16 {self.val(16)}, {ty} {g}, align 1')
        self.new('i8', f'load {volatile}i8, {ty} getelementptr (i8, {ty} {g}, i16 {self.r.randrange(2)}), align 1')


if __name__ == '__main__':
    print(Program(int(sys.argv[1])).src, end='')
