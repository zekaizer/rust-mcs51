#!/usr/bin/env python3
"""Random LLVM IR for what C and Rust seldom give the backend: integers of odd widths, phi and select of pointers, pairs as
return values, volatile access of any width, operations that no optimizer has simplified, blocks of bytes between arrays whose
address space names their memory.

    gen_ir.py SEED     a program for corpus/run.py without its RUN line

The same seed gives the same program. It has no undefined behaviour and no poison: shift amounts are masked, divisors are
odd and positive, no instruction has flags such as nsw. llubi checks this and gives the expected output (corpus/fuzz.py);
`hosted` makes the module it runs.
"""
import random, re, sys

OUTPUT = 120                # bytes per call of run_tests
WIDTHS = [(1, 8), (8, 34), (16, 24), (32, 12), (64, 3)] + \
    [(w, 1.2) for w in (2, 3, 4, 5, 7, 9, 12, 15, 17, 24, 31, 33, 40, 48, 63)] + [(65, .3), (96, .3), (127, .3), (128, .6)]
PAIRS = ['{ i1, i8 }', '{ i1, i16 }', '{ i8, i8 }', '{ i8, i16 }', '{ i16, i1 }', '{ i16, i16 }', '{ i32, i1 }', '{ i8, i1 }',
         '{ i1, i32 }', '{ i16, i8 }', '{ i8, i8, i8 }', '{ i32, i32 }', '{ i16, i16, i16 }', '{ i8, i32 }']
IN, OUT, ROOM = 0x7D00, 0x7C00, 272
XDATA = 'ptr addrspace(4)'
SPACES = {1: 'global', 2: 'global', 4: 'global', 5: 'constant'}     # direct and indirect internal RAM, XDATA, CODE
HEAD = f'''target triple = "mcs51"
@pos = internal global i8 0
define internal void @put(i8 %v) noinline {{
  %p = load i8, ptr @pos
  %i = zext i8 %p to i16
  %q = getelementptr i8, {XDATA} inttoptr (i16 {OUT} to {XDATA}), i16 %i
  store volatile i8 %v, {XDATA} %q
  %n = add i8 %p, 1
  store i8 %n, ptr @pos
  ret void
}}
'''


def hosted(text, vectors, datalayout):
    """The module with its output and input in the global @OUT, which stands for XDATA from OUT on, and a `main` that does
    what support/crt0.s does and then gives each byte of the output to @result."""
    at = lambda address: f'ptr getelementptr (i8, ptr @OUT, i16 {address - OUT})'
    text = re.sub(r'ptr(| addrspace\(4\)) inttoptr \(i16 (\d+) to ptr\1\)', lambda m: at(int(m[2])), text)
    text = re.sub(r'= inttoptr i16 (%[\w.]+) to ptr addrspace\(4\)', rf'= getelementptr i8, {at(0)}, i16 \1', text)
    body = ''
    for v in range(0, 32, 16):
        body += ''.join(f'  store i8 {b}, {at(IN + i)}\n' for i, b in enumerate(vectors[v:v + 16]))
        body += '  call void @run_tests()\n'
    for i in range(256):
        body += f'  %o{i} = load volatile i8, {at(OUT + i)}\n  call void @result(i8 %o{i})\n'
    text = re.sub(r' addrspace\(\d\)', '', text)
    text = re.sub(r'@llvm\.mem\w+(?:\.p\d)+', lambda m: re.sub(r'\.p\d', '.p0', m[0]), text)
    parts = re.split(r'(?m)^(declare .*\n)', text)       # the same intrinsic for two memories is one now
    text = ''.join(parts[::2]) + ''.join(dict.fromkeys(parts[1::2]))
    return f'target datalayout = "{datalayout}"\n' + text + \
        f'\n@OUT = global [{ROOM} x i8] zeroinitializer, align 256\ndefine void @result(i8 %v) {{\n  ret void\n}}\n' + \
        f'define i32 @main() {{\n{body}  ret i32 0\n}}\n'


class Program:
    def __init__(self, seed):
        self.r = random.Random(f'ir {seed}')
        self.n = 0
        self.declared, self.globals, self.named, self.funs = {}, [], [], []
        self.src = self.build()

    def p(self, x):
        return self.r.random() < x

    def pick(self, *weighted):
        return self.r.choices([x for x, _ in weighted], [w for _, w in weighted])[0]

    def width(self, limit=128):
        return self.pick(*[(w, k) for w, k in WIDTHS if w <= limit])

    # -- the function being written

    def start(self, params):
        self.lines, self.vals, self.block, self.bytes = [], list(params), 'entry', 0
        self.slots = []         # local arrays: (name, element width, length)

    def name(self):
        self.n += 1
        return f'%v{self.n}'

    def emit(self, text):
        self.lines.append('  ' + text)

    def new(self, ty, text):
        x = self.name()
        self.emit(f'{x} = {text}')
        self.vals.append((x, ty))
        return x

    def label(self, name):
        self.lines.append(f'{name}:')
        self.block = name

    def labels(self, *names):
        self.n += 1
        return [f'{x}{self.n}' for x in names]

    def const(self, w):
        hi = (1 << w) - 1
        v = self.r.choice([0, 1, 1, 2, 3, 5, 7, 10, 16, 0x55, 0x7f, 0x80, 0xff, 0x100, 1000, 0x1234, hi, hi >> 1, (hi >> 1) + 1,
                           self.r.randint(0, hi), self.r.randint(0, hi), 1 << self.r.randrange(w)]) & hi
        if w == 1:
            return 'true' if v else 'false'
        return str(v - (hi + 1) if v > hi >> 1 and self.p(.5) else v)

    def val(self, w, const=.12):
        """An integer of `w` bits."""
        ty = f'i{w}'
        if self.p(const):
            return self.const(w)
        same = [x for x, t in self.vals if t == ty]
        if same and self.p(.75):
            return self.r.choice(same[-8:])
        other = [(x, int(t[1:])) for x, t in self.vals if t[0] == 'i']
        if other and self.p(.7):
            x, o = self.r.choice(other[-10:])
            if o != w:
                return self.new(ty, f'{"trunc" if o > w else self.r.choice(["zext", "sext"])} i{o} {x} to {ty}')
        return self.input(w)

    def input(self, w):
        if w % 8 == 0 and w <= 64:
            at = self.r.randrange(17 - w // 8)
            return self.new(f'i{w}', f'load volatile i{w}, {XDATA} inttoptr (i16 {IN + at} to {XDATA}), align 1')
        x = self.input(8 if w < 8 or self.p(.3) else 16 if w < 16 or self.p(.5) else 32 if w < 32 or self.p(.5) else 64)
        o = int(self.vals[-1][1][1:])
        return x if o == w else self.new(f'i{w}', f'{"trunc" if o > w else self.r.choice(["zext", "sext"])} i{o} {x} to i{w}')

    def intrinsic(self, name, ret, *args):
        """A call; `args` are typed operands."""
        types = ', '.join(re.match(r'ptr(?: addrspace\(\d\))?(?= )|.*(?= )', a)[0] for a in args)
        self.declared[name] = f'declare {ret} @{name}({types})'
        text = f'call {ret} @{name}({", ".join(args)})'
        return self.emit(text) if ret == 'void' else self.new(ret, text)

    # -- operations

    def op(self, depth=1):
        k = self.pick(('arith', 14), ('bits', 10), ('shift', 12), ('div', 5), ('cmp', 10), ('select', 8), ('cast', 8),
                      ('intrinsic', 14), ('overflow', 5), ('memory', 14), ('pointer', 7), ('pair', 4), ('call', 9), ('freeze', 1),
                      ('vector', 1), ('copy', 3), ('block', 12 * bool(self.named)), ('local', 4), ('if', 6 * depth), ('loop', 6 * depth),
                      ('switch', 4 * depth))
        getattr(self, 'op_' + k)()

    def op_arith(self):
        w = self.width()
        self.new(f'i{w}', f'{self.r.choice(["add", "sub", "mul"] if w <= 64 else ["add", "sub"])} i{w} {self.val(w)}, {self.val(w, .25)}')

    def op_bits(self):
        w = self.width()
        self.new(f'i{w}', f'{self.r.choice(["and", "or", "xor"])} i{w} {self.val(w)}, {self.val(w, .4)}')

    def amount(self, w):
        """A shift amount below `w`."""
        if self.p(.55):
            return str(self.r.choice([1, w - 1, w // 2, self.r.randrange(w), min(8, w - 1)]))
        return self.new(f'i{w}', f'and i{w} {self.val(w, 0)}, {(1 << w.bit_length() - 1) - 1}')

    def op_shift(self):
        w = max(2, self.width())
        a = self.val(w)
        self.new(f'i{w}', f'{self.r.choice(["shl", "lshr", "ashr"])} i{w} {a}, {self.amount(w)}')

    def op_div(self):
        w = max(3, self.width(64))
        op = self.r.choice(['udiv', 'urem', 'sdiv', 'srem'])
        a, half = self.val(w), (1 << w - 1) - 1
        if self.p(.5):
            b = str(self.r.choice([k for k in (2, 3, 5, 7, 8, 10, 16, 60, 100, 128, 1000, half) if k <= half]))
        else:
            b = self.val(w, 0)
            if op[0] == 's':
                b = self.new(f'i{w}', f'and i{w} {b}, {half}')
            b = self.new(f'i{w}', f'or i{w} {b}, 1')
        self.new(f'i{w}', f'{op} i{w} {a}, {b}')

    def condition(self):
        if self.p(.25):
            return self.val(1, 0)
        w = self.width()
        op = self.r.choice(['eq', 'ne', 'ult', 'ule', 'ugt', 'uge', 'slt', 'sle', 'sgt', 'sge'])
        return self.new('i1', f'icmp {op} i{w} {self.val(w, 0)}, {self.val(w, .4)}')

    def op_cmp(self):
        self.condition()

    def op_select(self):
        w = self.width()
        a, b = self.val(w), self.val(w)
        self.new(f'i{w}', f'select i1 {self.condition()}, i{w} {a}, i{w} {b}')

    def op_cast(self):
        self.vals.append((self.input(8), 'i8'))
        a, b = self.width(), self.width()
        if a != b:
            self.new(f'i{b}', f'{"trunc" if a > b else self.r.choice(["zext", "sext"])} i{a} {self.val(a, 0)} to i{b}')

    def op_freeze(self):
        w = self.width()
        self.new(f'i{w}', f'freeze i{w} {self.val(w, 0)}')

    def op_intrinsic(self):
        w = self.width(64)
        ty = f'i{w}'
        k = self.pick(('count', 4), ('swap', 2), ('reverse', 1), ('funnel', 4), ('sat', 5), ('minmax', 5), ('abs', 2), ('order', 3),
                      ('shift_sat', .5))
        a = f'{ty} {self.val(w, 0)}'
        if k == 'count':
            f = self.r.choice(['ctpop', 'ctlz', 'cttz'])
            self.intrinsic(f'llvm.{f}.{ty}', ty, a, *(['i1 false'] if f != 'ctpop' else []))
        elif k == 'swap':
            w = self.r.choice([16, 16, 32, 48, 64])
            self.intrinsic(f'llvm.bswap.i{w}', f'i{w}', f'i{w} {self.val(w, 0)}')
        elif k == 'reverse':
            self.intrinsic(f'llvm.bitreverse.{ty}', ty, a)
        elif k == 'funnel':
            b = f'{ty} {self.val(w, 0)}' if self.p(.4) else a
            n = self.r.randrange(w) if self.p(.6) else self.val(w, 0)
            self.intrinsic(f'llvm.{self.r.choice(["fshl", "fshr"])}.{ty}', ty, a, b, f'{ty} {n}' if w > 1 else 'i1 true')
        elif k == 'sat':
            self.intrinsic(f'llvm.{self.r.choice(["uadd", "usub", "sadd", "ssub"])}.sat.{ty}', ty, a, f'{ty} {self.val(w, .3)}')
        elif k == 'shift_sat' and w > 1:
            self.intrinsic(f'llvm.{self.r.choice(["ushl", "sshl"])}.sat.{ty}', ty, a, f'{ty} {self.amount(w)}')
        elif k == 'minmax':
            self.intrinsic(f'llvm.{self.r.choice(["umin", "umax", "smin", "smax"])}.{ty}', ty, a, f'{ty} {self.val(w, .3)}')
        elif k == 'abs':
            self.intrinsic(f'llvm.abs.{ty}', ty, a, 'i1 false')
        elif k == 'order':
            self.intrinsic(f'llvm.{self.r.choice(["ucmp", "scmp"])}.i8.{ty}', 'i8', a, f'{ty} {self.val(w, .3)}')

    def op_overflow(self):
        w = self.width(32)
        ty = f'i{w}'
        f = f'llvm.{self.r.choice("us")}{self.r.choice(["add", "sub", "mul"])}.with.overflow.{ty}'
        x = self.intrinsic(f, f'{{ {ty}, i1 }}', f'{ty} {self.val(w, 0)}', f'{ty} {self.val(w, .3)}')
        self.vals.pop()
        parts = [(ty, 0), ('i1', 1)]
        for t, i in parts if self.p(.7) else parts[self.r.randrange(2):][:1]:
            self.new(t, f'extractvalue {{ {ty}, i1 }} {x}, {i}')

    # -- memory

    def element(self, room, w):
        """The text of a pointer to `w` bits inside one of the arrays of `room`: (name, element width, length, mutable)."""
        g, e, n, _ = room
        if self.p(.4):
            return f'ptr getelementptr (i{e}, ptr {g}, i16 {self.r.randrange(n)})' if g[0] == '@' else \
                f'ptr {self.new("ptr", f"getelementptr i{e}, ptr {g}, i16 {self.r.randrange(n)}")}'
        i = self.val(self.r.choice([8, 16]), 0)
        t = next(t for x, t in self.vals if x == i)
        i = self.new(t, f'and {t} {i}, {n - 1}')
        if t == 'i8':
            i = self.new('i16', f'zext i8 {i} to i16')
        x = self.name()
        self.emit(f'{x} = getelementptr {self.r.choice(["", "inbounds "])}i{e}, ptr {g}, i16 {i}')
        return f'ptr {x}'

    def op_memory(self):
        rooms = [g for g in self.globals + self.slots]
        if not rooms or self.p(.2):     # an integer of any width in a place of its own
            w = self.width()
            g = f'@s{w}'
            self.declared[g] = f'{g} = internal global i{w} 0'
            how = self.r.choice(['', 'volatile '])
            self.emit(f'store {how}i{w} {self.val(w, 0)}, ptr {g}, align 1')
            if self.p(.5):
                self.op(0)
            self.new(f'i{w}', f'load {how}i{w}, ptr {g}, align 1')
            return
        g = self.r.choice(rooms)
        e = g[1]
        if g[3] and self.p(.5):
            v = self.val(e)
            self.emit(f'store {self.r.choice(["", "", "volatile "])}i{e} {v}, {self.element(g, e)}, align 1')
        else:
            p = self.element(g, e)
            self.new(f'i{e}', f'load {self.r.choice(["", "", "volatile "])}i{e}, {p}, align 1')

    def op_local(self):
        if len(self.slots) > 1 or self.block != 'entry':
            return self.op_memory()
        w, n = self.r.choice([8, 8, 16, 32]), self.r.choice([2, 4, 8])
        x = self.name()
        self.emit(f'{x} = alloca [{n} x i{w}], align 1')
        for i in range(n):
            q = x if i == 0 else self.name()
            v = self.val(w)
            if i:
                self.emit(f'{q} = getelementptr i{w}, ptr {x}, i16 {i}')
            self.emit(f'store i{w} {v}, ptr {q}, align 1')
        self.slots.append((x, w, n, True))

    def rooms(self, e, mutable=False):
        return [g for g in self.globals if g[1] == e and (g[3] or not mutable)]

    def op_pointer(self):
        """A pointer chosen at run time among globals that are all in RAM or all constant, then an access through it."""
        e = self.r.choice([8, 16, 32])
        ram = self.p(.7)
        rooms = [g for g in self.globals if g[1] == e and g[3] == ram]
        if not rooms:
            return self.op_memory()
        a, b = self.element(self.r.choice(rooms), e), self.element(self.r.choice(rooms), e)
        c = self.condition()
        if self.p(.5):
            q = self.name()
            self.emit(f'{q} = select i1 {c}, {a}, {b}')
        else:
            t, f, j = self.labels('t', 'f', 'j')
            self.emit(f'br i1 {c}, label %{t}, label %{f}')
            self.label(t)
            self.emit(f'br label %{j}')
            self.label(f)
            if ram and self.p(.5):
                self.emit(f'store i{e} {self.const(e)}, {b}, align 1')
            self.emit(f'br label %{j}')
            self.label(j)
            q = self.name()
            self.emit(f'{q} = phi ptr [ {a[4:]}, %{t} ], [ {b[4:]}, %{f} ]')
        if ram and self.p(.4):
            self.emit(f'store i{e} {self.val(e)}, ptr {q}, align 1')
        self.new(f'i{e}', f'load i{e}, ptr {q}, align 1')

    def op_copy(self):
        to = self.r.choice([g for g in self.globals if g[3]] or [None])
        if not to:
            return self.op_memory()
        size = to[1] // 8 * to[2]
        if self.p(.4):
            n = str(self.r.randint(1, size)) if self.p(.6) else self.new('i16', f'and i16 {self.val(16, 0)}, {size - 1}')
            return self.intrinsic('llvm.memset.p0.i16', 'void', f'ptr {to[0]}', f'i8 {self.val(8)}', f'i16 {n}', 'i1 false')
        source = self.r.choice(self.globals)
        size = min(size, source[1] // 8 * source[2])
        half = size // 2
        if source is to:            # both halves of one array; memmove may overlap
            how, k = self.r.choice([('memcpy', half), ('memmove', self.r.randint(1, half))])
            source, n = f'ptr getelementptr (i8, ptr {to[0]}, i16 {k})', half
        else:
            how, source, n = self.r.choice(['memcpy', 'memmove']), f'ptr {source[0]}', self.r.randint(1, size)
        self.intrinsic(f'llvm.{how}.p0.p0.i16', 'void', f'ptr {to[0]}', source, f'i16 {n}', 'i1 false')

    def op_block(self):
        """memcpy, memmove or memset where a pointer names its memory, then a look at the result."""
        arrays = [('ptr', g, w // 8 * n, ram) for g, w, n, ram in self.globals] + self.named
        to = self.r.choice([a for a in arrays if a[3]])
        source = self.r.choice(self.named if to[0] == 'ptr' else arrays)
        size = to[2]
        at = lambda a, k: f'{a[0]} getelementptr (i8, {a[0]} {a[1]}, i16 {k})' if k else f'{a[0]} {a[1]}'
        mangled = lambda a: 'p' + (re.findall(r'\d', a[0]) or '0')[0]
        volatile = f'i1 {"true" if self.p(.2) else "false"}'
        amount = lambda most: self.r.randint(0, most) if self.p(.5) else \
            self.new('i16', f'and i16 {self.val(16, 0)}, {(1 << most.bit_length() - 1) - 1}')
        if self.p(.25):
            k = self.r.randrange(size // 2)
            n = amount(size - k)
            self.intrinsic(f'llvm.memset.{mangled(to)}.i16', 'void', at(to, k), f'i8 {self.val(8)}', f'i16 {n}', volatile)
        else:
            how, a, b = self.r.choice(['memcpy', 'memmove']), 0, 0
            if source is to:        # they overlap, one way or the other
                how, a, b = 'memmove', self.r.randrange(size // 2), self.r.randrange(size // 2)
            n = amount(min(size, source[2]) - max(a, b))
            self.intrinsic(f'llvm.{how}.{mangled(to)}.{mangled(source)}.i16', 'void', at(to, a), at(source, b), f'i16 {n}', volatile)
        w = self.r.choice([w for w in (8, 16, 32) if w // 8 <= size])
        self.new(f'i{w}', f'load i{w}, {at(to, self.r.randrange(size - w // 8 + 1))}, align 1')

    # -- aggregates and calls

    def fields(self, ty):
        return ty.strip('{ }').split(', ')

    def aggregate(self, ty):
        x = 'poison'
        for i, t in enumerate(self.fields(ty)):
            v = self.val(int(t[1:]))
            y = self.name()
            self.emit(f'{y} = insertvalue {ty} {x}, {t} {v}, {i}')
            x = y
        return x

    def split(self, ty, x):
        for i, t in enumerate(self.fields(ty)):
            self.new(t, f'extractvalue {ty} {x}, {i}')

    def op_pair(self):
        ty = self.r.choice(PAIRS)
        a, b = self.aggregate(ty), self.aggregate(ty)
        x = self.name()
        self.emit(f'{x} = select i1 {self.condition()}, {ty} {a}, {ty} {b}')
        self.split(ty, x)

    def op_vector(self):
        n, e = self.r.choice([(2, 8), (4, 8), (2, 16)])
        ty = f'<{n} x i{e}>'
        a, b = [self.name() for _ in 'ab']
        w = n * e
        x, y = self.val(w, 0), self.val(w, 0)
        self.emit(f'{a} = bitcast i{w} {x} to {ty}')
        self.emit(f'{b} = bitcast i{w} {y} to {ty}')
        c = self.name()
        self.emit(f'{c} = {self.r.choice(["add", "sub", "mul", "and", "xor", "or"])} {ty} {a}, {b}')
        k = self.r.randrange(3)
        if k == 0:
            self.new(f'i{w}', f'bitcast {ty} {c} to i{w}')
        elif k == 1:
            self.new(f'i{e}', f'extractelement {ty} {c}, i32 {self.r.randrange(n)}')
        else:
            self.intrinsic(f'llvm.vector.reduce.{self.r.choice(["add", "xor", "umax"])}.v{n}i{e}', f'i{e}', f'{ty} {c}')

    def op_call(self, f=None):
        if not self.funs:
            return self.op_arith()
        ret, name, params = f or self.r.choice(self.funs)
        args = ', '.join(f'{t} {self.val(int(t[1:]))}' if t != 'ptr' else f'ptr {self.r.choice(self.rooms(8, True))[0]}' for t in params)
        text = f'call {ret} {name}({args})'
        if ret == 'void':
            return self.emit(text)
        if ret[0] == 'i':
            return self.new(ret, text)
        x = self.name()
        self.emit(f'{x} = {text}')
        self.split(ret, x)

    # -- control flow: what a block defines is visible only inside it

    def inside(self, name, n):
        """Writes a block with `n` operations and returns the label that ends it and the values it can hand on."""
        keep = len(self.vals)
        self.label(name)
        for _ in range(n):
            self.op(0)
        inner, end = self.vals[:], self.block
        del self.vals[keep:]
        return end, inner

    def hand_on(self, inner, w):
        """A value for a phi, from the values visible at the end of a block."""
        same = [x for x, t in inner[-12:] if t == f'i{w}']
        return self.r.choice(same) if same and self.p(.9) else self.const(w)

    def op_if(self):
        c = self.condition()
        t, f, j = self.labels('then', 'else', 'join')
        two = self.p(.6)
        here = self.block
        before = self.vals[:]
        self.emit(f'br i1 {c}, label %{t}, label %{f if two else j}')
        ends = [self.inside(t, self.r.randint(1, 3))]
        self.emit(f'br label %{j}')
        if two:
            ends.append(self.inside(f, self.r.randint(1, 3)))
            self.emit(f'br label %{j}')
        else:
            ends.append((here, before))
        self.label(j)
        self.phis(ends)

    def phis(self, ends):
        widths = [int(t[1:]) for x, t in ends[0][1][-6:] if t[0] == 'i'] or [8]
        for _ in range(self.r.randint(1, 3)):
            w = self.r.choice(widths)
            self.new(f'i{w}', f'phi i{w} ' + ', '.join(f'[ {self.hand_on(vals, w)}, %{end} ]' for end, vals in ends))

    def op_switch(self):
        w = self.r.choice([8, 8, 16, 32, 3])
        v = self.val(w, 0)
        first = self.r.randrange(4)
        n = self.r.randint(2, 6)
        cases = range(first, min(first + n, 1 << w - 1)) if self.p(.6) else sorted(self.r.sample(range(1 << min(w - 1, 9)), min(n, 3)))
        if self.p(.6):          # most inputs reach a case
            v = self.new(f'i{w}', f'and i{w} {v}, 7')
        self.n += 1
        d, j = f'other{self.n}', f'join{self.n}'
        names = [f'case{self.n}_{k}' for k, _ in enumerate(cases)]
        self.emit(f'switch i{w} {v}, label %{d} [ ' + ' '.join(f'i{w} {c}, label %{x}' for c, x in zip(cases, names)) + ' ]')
        ends = []
        for x in names + [d]:
            ends.append(self.inside(x, self.r.randint(0, 1)))
            self.emit(f'br label %{j}')
        self.label(j)
        self.phis(ends)

    def op_loop(self):
        w = self.r.choice([8, 8, 16, 16, 32, 5])
        n = str(self.r.randint(1, 7)) if self.p(.5) else self.new(f'i{w}', f'and i{w} {self.val(w, 0)}, 7')
        head, body, done = self.labels('head', 'body', 'done')
        here = self.block
        state = [(self.name(), int(t[1:]), x) for x, t in self.r.sample(self.vals, min(len(self.vals), self.r.randint(1, 3))) if t[0] == 'i']
        i, after = self.name(), self.name()
        self.emit(f'br label %{head}')
        self.label(head)
        at = len(self.lines)
        keep = len(self.vals)
        self.vals += [(i, f'i{w}')] + [(x, f'i{t}') for x, t, _ in state]
        c = self.name()
        phis = [f'  {i} = phi i{w} [ 0, %{here} ], [ {after}, %LATCH ]']
        self.emit(f'{c} = icmp {self.r.choice(["ult", "slt", "ne"] if w > 4 else ["ult", "ne"])} i{w} {i}, {n}')
        self.emit(f'br i1 {c}, label %{body}, label %{done}')
        end, inner = self.inside(body, self.r.randint(1, 4))
        self.emit(f'{after} = add i{w} {i}, 1')
        self.emit(f'br label %{head}')
        phis += [f'  {x} = phi i{t} [ {start}, %{here} ], [ {self.hand_on(inner, t)}, %LATCH ]' for x, t, start in state]
        self.lines[at:at] = [l.replace('LATCH', end) for l in phis]
        self.label(done)
        del self.vals[keep:]
        self.vals += [(x, f'i{t}') for x, t, _ in state] or [(i, f'i{w}')]

    # -- functions

    def output(self, x, ty):
        w = int(ty[1:])
        whole = (w + 7) // 8 * 8
        if whole != w:
            y = self.name()
            self.emit(f'{y} = zext {ty} {x} to i{whole}')
            x = y
        for k in range(0, whole, 8):
            b = x
            if k:
                b = self.name()
                self.emit(f'{b} = lshr i{whole} {x}, {k}')
            if whole > 8:
                c = self.name()
                self.emit(f'{c} = trunc i{whole} {b} to i8')
                b = c
            self.emit(f'call void @put(i8 {b})')
        self.bytes += whole // 8

    def make_global(self):
        w, n, ram = self.r.choice([8, 8, 8, 16, 16, 32]), self.r.choice([4, 8, 8, 16]), self.p(.7)
        g = f'@g{len(self.globals)}'
        values = ', '.join(f'i{w} {self.const(w)}' for _ in range(n))
        self.globals.append((g, w, n, ram))
        self.declared[g] = f'{g} = internal {"global" if ram else "constant"} [{n} x i{w}] [{values}]'

    def make_named(self):
        space = self.r.choice([s for s, kind in SPACES.items() if self.named or kind == 'global'])   # one that can be written
        n = self.r.choice([3, 5, 8, 12, 16])
        g, ty = f'@m{len(self.named)}', f'ptr addrspace({space})'
        self.named.append((ty, g, n, SPACES[space] == 'global'))
        values = ', '.join(f'i8 {self.const(8)}' for _ in range(n))
        self.declared[g] = f'{g} = internal addrspace({space}) {SPACES[space]} [{n} x i8] [{values}]'

    def make_function(self):
        name = f'@f{len(self.funs)}'
        ret = self.pick((f'i{self.width()}', 6), (self.r.choice(PAIRS), 5), ('void', 1))
        if self.p(.25):     # more than registers hold
            params = [f'i{self.width(32) if self.p(.15) else 8}' for _ in range(self.r.randint(8, 13))]
        else:
            params = [f'i{self.width()}' for _ in range(self.r.randint(1, 4))]
        if self.p(.2) and self.rooms(8, True):
            params.append('ptr')
        names = [(self.name(), t) for t in params]
        self.start([(x, t) for x, t in names if t != 'ptr'])
        for x, t in names:
            if t == 'ptr':
                self.slots.append((x, 8, 4, True))
        for _ in range(self.r.randint(1, 7)):
            self.op()
        if ret == 'void':
            v = self.vals[-1]
            self.output(*v) if v[1][0] == 'i' else None
            self.emit('ret void')
        else:
            self.emit(f'ret {ret} {self.val(int(ret[1:]), .05) if ret[0] == "i" else self.aggregate(ret)}')
        head = f'define internal {ret} {name}({", ".join(f"{t} {x}" for x, t in names)}) {self.r.choice(["noinline", "noinline nounwind", "nounwind"])}'
        self.functions.append(f'{head} {{\nentry:\n' + '\n'.join(self.lines) + '\n}\n')
        self.funs.append((ret, name, params))
        return self.bytes

    def build(self):
        self.functions = []
        for _ in range(self.pick((0, 2), (1, 4), (2, 4), (3, 2))):
            self.make_global()
        if self.p(.4):
            for _ in range(self.r.randint(1, 3)):
                self.make_named()
        written = sum(self.make_function() for _ in range(self.pick((0, 2), (1, 5), (2, 3), (3, 1))))
        self.start([])
        for f in self.funs:
            self.op_call(f)
        for _ in range(self.r.randint(0 if self.funs else 3, 6)):
            self.op()
        # `put` may run several times per call when a function writes inside a loop: leave room.
        left = OUTPUT - 4 * written
        for x, t in [v for v in self.vals if v[1][0] == 'i'][::-1]:
            if self.bytes + 16 <= left:
                self.output(x, t)
        self.emit('ret void')
        main = 'define void @run_tests() {\nentry:\n' + '\n'.join(self.lines) + '\n}\n'
        return HEAD + '\n'.join(self.declared.values()) + '\n\n' + '\n'.join(self.functions + [main])


if __name__ == '__main__':
    print(Program(int(sys.argv[1])).src, end='')
