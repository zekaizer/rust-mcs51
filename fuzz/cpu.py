"""An 8051 that runs one function and notes what others can see of it: calls, volatile accesses and the end.

It is stricter than the hardware. Reading a value that the code generator does not keep ends the run with Undefined: a
register behind a call that does not return it, or internal RAM above SP, which an interrupt can overwrite any time. AC,
OV and P read as 0, because no pass keeps them.
"""
import zlib

A, B, PSW, SP, DPL, DPH = 0xe0, 0xf0, 0xd0, 0x81, 0x82, 0x83
RETURN = 0xfffe     # where the function returns to


class Undefined(Exception):
    """The program reads something that has no value there."""


class Endless(Exception):
    pass


def noise(*key):
    """A byte that depends on everything in `key`."""
    return zlib.crc32(repr(key).encode()) & 0xff


class Cpu:
    def __init__(self, code, iram, xdata, volatile, calls, seed):
        """`volatile` has the addresses in XDATA, and in internal RAM as negative numbers, at which every access counts.
        `calls` has for each address of a function what it reads and what it returns, as direct addresses."""
        self.code, self.iram, self.xdata = code, bytearray(iram), bytearray(xdata)
        self.volatile, self.calls, self.seed = volatile, calls, seed
        self.sfr = {A: 0, B: 0, PSW: 0, DPL: 0, DPH: 0}
        self.carry = 0
        self.undefined = set()      # addresses in internal RAM, 0x100 more for special function registers, and 'c'
        self.events = []
        self.memory = lambda: b''   # what the events note besides themselves

    # Memory. `d` is a direct address, `i` an indirect one.

    def note(self, *event):
        self.events.append((*event, self.memory()))

    def changing(self, *where):
        """The value of something that the hardware changes."""
        value = noise(self.seed, len(self.events), *where)
        self.note('read', *where, value)
        return value

    def check(self, where):
        if where in self.undefined:
            name = where if isinstance(where, str) else f'0x{where & 0xff:02x}'
            raise Undefined(f'reads {name}, which has no value')

    def load(self, i):
        self.check(i)
        return self.changing('iram', i) if -i in self.volatile else self.iram[i]

    def store(self, i, value):
        self.undefined.discard(i)
        if -i in self.volatile:
            self.note('write', 'iram', i, value)
        self.iram[i] = value

    def get(self, d, latch=False):
        """`latch`: an instruction that writes the byte back reads what the program wrote to a port, others its pins."""
        if d < 0x80:
            return self.load(d)
        if d == SP:
            return self.sp
        if d == PSW:
            self.check('c')
            return self.sfr[PSW] & 0x7f | self.carry << 7
        if d in self.sfr:
            self.check(0x100 + d)
            return self.sfr[d]
        return self.changing('latch' if latch else 'sfr', d)

    def set(self, d, value):
        if d < 0x80:
            self.store(d, value)
        elif d == SP:
            self.move_stack(value)
        elif d == PSW:
            self.set_carry(value >> 7)
            self.sfr[PSW] = value & 0x3a    # AC, OV and P are not kept
        elif d in self.sfr:
            self.undefined.discard(0x100 + d)
            self.sfr[d] = value
        else:
            self.note('write', 'sfr', d, value)

    def move_stack(self, value):
        self.undefined.update(range(value + 1, self.sp + 1))
        self.sp = value

    def push(self, value):
        self.sp += 1
        if self.sp > 0xff:
            raise Undefined('leaves internal RAM with SP')
        self.store(self.sp, value)

    def pop(self):
        value = self.load(self.sp)
        self.move_stack(self.sp - 1)
        return value

    # A function saves registers whether they have a value or not.

    def key(self, d):
        return 'c' if d == PSW else d if d < 0x80 else 0x100 + d

    def save(self, d):
        known = self.key(d) not in self.undefined
        self.undefined.discard(self.key(d))
        self.push(self.get(d))
        if not known:
            self.undefined.update((self.sp, self.key(d)))

    def restore(self, d):
        known = self.sp not in self.undefined
        self.undefined.discard(self.sp)
        self.set(d, self.pop())
        if not known:
            self.undefined.add(self.key(d))

    def set_carry(self, value):
        self.undefined.discard('c')
        self.carry = int(bool(value))

    def get_carry(self):
        self.check('c')
        return self.carry

    def get_bit(self, b, latch=False):
        if b < 0x80:
            return self.load(0x20 + (b >> 3)) >> (b & 7) & 1
        return self.get(b & 0xf8, latch) >> (b & 7) & 1

    def set_bit(self, b, value):
        d = 0x20 + (b >> 3) if b < 0x80 else b & 0xf8
        if d >= 0x80 and d not in self.sfr and d != SP:
            self.note('bit', b, value)
        else:
            self.set(d, self.get(d) & ~(1 << (b & 7)) | value << (b & 7))

    @property
    def dptr(self):
        return self.get(DPL) | self.get(DPH) << 8

    def pointer(self):
        """DPTR as an address in XDATA."""
        address = self.dptr
        if address >= len(self.xdata):
            raise Undefined(f'uses XDATA at 0x{address:04x}')
        return address

    def load_xdata(self, address):
        return self.changing('xdata', address) if address in self.volatile else self.xdata[address]

    def store_xdata(self, address, value):
        if address in self.volatile:
            self.note('write', 'xdata', address, value)
        self.xdata[address] = value

    def constant(self, address):
        address &= 0xffff
        return self.code[address] if address < len(self.code) else 0xff

    # Execution.

    def byte(self):
        if self.pc >= len(self.code):
            raise Undefined(f'runs 0x{self.pc:04x}, where there is no code')
        self.pc += 1
        return self.code[self.pc - 1]

    def jump(self, offset, condition=True):
        if condition:
            self.pc = (self.pc + (offset ^ 0x80) - 0x80) & 0xffff

    def call(self, target):
        self.push(self.pc & 0xff)
        self.push(self.pc >> 8)
        self.go(target)

    def go(self, target):
        """A function can end with a jump to another one, which returns to its caller."""
        self.pc = target
        if target in self.calls:
            reads, returns, changes, pushed = self.calls[target]
            self.note('call', target, *(self.get_carry() if r == 'c' else self.get(r) for r in reads),
                      *(self.iram[self.sp - 2 - n & 0xff] for n in range(pushed)))
            for r in changes:
                value = noise(self.seed, len(self.events), 'result', r)
                self.set_carry(value & 1) if r == 'c' else self.set(r, value)
                if r not in returns:
                    self.undefined.add(r if r == 'c' or r < 0x80 else 0x100 + r)
            self.ret()

    def ret(self):
        high = self.pop()
        self.pc = high << 8 | self.pop()

    def run(self, start, sp, limit):
        """Runs the function at `start` until it returns. NOP does not count for the limit."""
        self.sp = sp
        self.undefined.update(range(sp + 1, 0x100))
        self.pc = RETURN
        self.call(start)
        while limit:
            if self.pc == RETURN:
                if self.sp != sp:
                    raise Undefined(f'returns with SP {self.sp - sp:+}')
                return
            limit -= self.code[self.pc:self.pc + 1] != b'\0'
            self.step()
        raise Endless

    def add(self, x, carry):
        total = self.get(A) + x + carry
        self.set_carry(total >> 8)
        self.set(A, total & 0xff)

    def subtract(self, x):
        difference = self.get(A) - x - self.get_carry()
        self.set_carry(difference < 0)
        self.set(A, difference & 0xff)

    def compare(self, x, y):
        offset = self.byte()
        self.set_carry(x < y)
        self.jump(offset, x != y)

    def step(self):
        op = self.byte()
        group, low = op >> 4, op & 15
        if low < 4 or op in (0x84, 0xa4, 0xc4):
            return self.other(op)
        # The operand of most instructions: @Ri or Rn, a direct address, or none (A or a constant) for 4.
        if low == 5 or low >= 8:
            d = self.byte() if low == 5 else low & 7
            read, write = (lambda: self.get(d, group in (0, 1, 13))), (lambda v: self.set(d, v))
        elif low >= 6:
            read, write = (lambda: self.load(self.get(low & 1))), (lambda v: self.store(self.get(low & 1), v))
        else:
            read, write = (lambda: self.get(A)), (lambda v: self.set(A, v))
        if group in (2, 3, 4, 5, 6, 9):
            x = self.byte() if low == 4 else read()
        if group == 0:
            write(read() + 1 & 0xff)
        elif group == 1:
            write(read() - 1 & 0xff)
        elif group == 2:
            self.add(x, 0)
        elif group == 3:
            self.add(x, self.get_carry())
        elif group == 4:
            self.set(A, self.get(A) | x)
        elif group == 5:
            self.set(A, self.get(A) & x)
        elif group == 6:
            self.set(A, self.get(A) ^ x)
        elif group == 7:
            write(self.byte())
        elif group == 8:
            # MOV direct,direct has its source first.
            value = read()
            self.set(self.byte(), value)
        elif group == 9:
            self.subtract(x)
        elif group == 10 and low != 5:
            write(self.get(self.byte()))
        elif group == 11:
            # low 5 compares A with the direct byte, all others their operand with a constant.
            x, y = (self.get(A), read()) if low == 5 else (read(), self.byte())
            self.compare(x, y)
        elif group == 12:
            a, x = self.get(A), read()
            write(a)
            self.set(A, x)
        elif group == 13 and (low == 5 or low >= 8):
            offset = self.byte()
            value = read() - 1 & 0xff
            write(value)
            self.jump(offset, value != 0)
        elif group == 14:
            self.set(A, 0 if low == 4 else read())
        elif group == 15:
            if low == 4:
                write(read() ^ 0xff)
            else:
                write(self.get(A))
        else:
            raise Undefined(f'runs the instruction 0x{op:02x} at 0x{self.pc - 1:04x}')

    def other(self, op):
        """The instructions that have no choice of operands."""
        get, set, byte = self.get, self.set, self.byte
        if op & 0x1f == 0x01 or op & 0x1f == 0x11:
            target = byte() | (op >> 5) << 8 | (self.pc & 0xf800)
            if op & 0x10:
                self.call(target)
            else:
                self.go(target)
        elif op == 0x00:
            pass
        elif op in (0x02, 0x12):
            target = byte() << 8 | byte()
            if op == 0x02:
                self.go(target)
            else:
                self.call(target)
        elif op in (0x22, 0x32):
            self.ret()
        elif op == 0x73:
            self.pc = get(A) + self.dptr & 0xffff
        elif op == 0x03:
            set(A, get(A) >> 1 | (get(A) & 1) << 7)
        elif op == 0x23:
            set(A, get(A) << 1 & 0xff | get(A) >> 7)
        elif op == 0x13:
            a, carry = get(A), self.get_carry()
            self.set_carry(a & 1)
            set(A, a >> 1 | carry << 7)
        elif op == 0x33:
            a, carry = get(A), self.get_carry()
            self.set_carry(a >> 7)
            set(A, a << 1 & 0xff | carry)
        elif op in (0x10, 0x20, 0x30):
            b, offset = byte(), byte()
            value = self.get_bit(b, op == 0x10)
            if op == 0x10 and value:
                self.set_bit(b, 0)
            self.jump(offset, value == (op != 0x30))
        elif op in (0x40, 0x50):
            offset = byte()
            self.jump(offset, self.get_carry() == (op == 0x40))
        elif op in (0x60, 0x70):
            offset = byte()
            self.jump(offset, (get(A) == 0) == (op == 0x60))
        elif op == 0x80:
            self.jump(byte())
        elif op in (0x42, 0x52, 0x62, 0x43, 0x53, 0x63):
            d = byte()
            x = get(A) if op & 1 == 0 else byte()
            y = get(d, True)
            set(d, x | y if op < 0x50 else x & y if op < 0x60 else x ^ y)
        elif op in (0x72, 0x82, 0xa0, 0xb0):
            bit = self.get_bit(byte()) ^ (op >= 0xa0)
            self.set_carry(self.get_carry() | bit if op in (0x72, 0xa0) else self.get_carry() & bit)
        elif op == 0x92:
            self.set_bit(byte(), self.get_carry())
        elif op == 0xa2:
            self.set_carry(self.get_bit(byte()))
        elif op == 0xb2:
            b = byte()
            self.set_bit(b, self.get_bit(b, True) ^ 1)
        elif op == 0xc2:
            self.set_bit(byte(), 0)
        elif op == 0xd2:
            self.set_bit(byte(), 1)
        elif op == 0xb3:
            self.set_carry(self.get_carry() ^ 1)
        elif op == 0xc3:
            self.set_carry(0)
        elif op == 0xd3:
            self.set_carry(1)
        elif op == 0x83:
            set(A, self.constant(get(A) + self.pc))
        elif op == 0x93:
            set(A, self.constant(get(A) + self.dptr))
        elif op == 0x84:
            a, b = get(A), get(B)
            set(A, a // b if b else noise(a))
            set(B, a % b if b else noise(a, 1))
            self.set_carry(0)
        elif op == 0xa4:
            product = get(A) * get(B)
            set(A, product & 0xff)
            set(B, product >> 8)
            self.set_carry(0)
        elif op == 0xc4:
            set(A, get(A) >> 4 | get(A) << 4 & 0xf0)
        elif op == 0x90:
            high = byte()
            set(DPL, byte())
            set(DPH, high)
        elif op == 0xa3:
            address = self.dptr + 1
            set(DPL, address & 0xff)
            set(DPH, address >> 8 & 0xff)
        elif op == 0xc0:
            self.save(byte())
        elif op == 0xd0:
            self.restore(byte())
        elif op == 0xe0:
            set(A, self.load_xdata(self.pointer()))
        elif op == 0xf0:
            self.store_xdata(self.pointer(), get(A))
        else:       # 0xa5, and MOVX @Ri, whose page is not the program's
            raise Undefined(f'runs the instruction 0x{op:02x} at 0x{self.pc - 1:04x}')
