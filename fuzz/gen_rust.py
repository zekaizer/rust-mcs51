#!/usr/bin/env python3
"""Random safe Rust, written the way firmware and its libraries use the language.

    gen_rust.py SEED     a program for corpus/run.py (`use io::*;`, `run_tests`) without its RUN line

The same seed gives the same program. A stock rustc for the host is the oracle, so by construction a program
- does not panic, with overflow checks on or off;
- does not depend on the width of usize: values of type usize are indices and lengths below 256;
- writes at most OUTPUT bytes per call of run_tests.
"""
import random, re, sys

OUTPUT = 120
INTS = [('u8', 34), ('u16', 26), ('u32', 12), ('i16', 9), ('i8', 7), ('i32', 6), ('u64', 3), ('i64', 2), ('u128', .5), ('i128', .5)]
CRC = {'u8': ['0x8c', '0xb8'], 'u16': ['0xa001', '0x8408'], 'u32': ['0xedb88320']}


def width(t):
    return int(t[1:])


def signed(t):
    return t[0] == 'i'


def is_int(t):
    return isinstance(t, str) and t[0] in 'ui' and t != 'usize'


def limits(t):
    w = width(t)
    return (-(1 << w - 1), (1 << w - 1) - 1) if signed(t) else (0, (1 << w) - 1)


def fits(wide, narrow, op):
    """Whether `narrow op narrow` never overflows in `wide`."""
    lo, hi = limits(narrow)
    ends = {'+': [lo + lo, hi + hi], '-': [lo - hi, hi - lo], '*': [lo * lo, hi * hi, lo * hi]}[op]
    return limits(wide)[0] <= min(ends) and max(ends) <= limits(wide)[1]


def par(s):
    """`s` as an operand or receiver."""
    if s[0] in '-!&*|{':
        return f'({s})'
    depth = 0
    for c in s:
        depth += (c in '([{') - (c in ')]}')
        if c == ' ' and depth == 0:
            return f'({s})'
    return s


def indent(lines):
    return ['    ' + l for l in lines]


class Var:
    def __init__(self, base, ty, mut=False, place=None, bound=None):
        self.base, self.ty, self.mut, self.place, self.bound = base, ty, mut, place or base, bound
        # An exclusive reference: a `move` closure would take it away.
        self.exclusive = mut and (self.place != base or ty[0] == 'slice' or base.startswith('self.'))


class Fn:
    def __init__(self, name, params, ret):
        self.name, self.params, self.ret, self.called = name, params, ret, False  # params: (type, mode)


class Chain:
    """An iterator: the expression, the pattern of an item and the variables the pattern binds."""
    def __init__(self, text, pat, vars, back=True, exact=True):
        self.text, self.pat, self.vars, self.back, self.exact = text, pat, vars, back, exact


class Program:
    def __init__(self, seed):
        self.r = random.Random(f'rust {seed}')
        self.count = 0
        self.scope, self.fns = [], []
        self.structs, self.enums = {}, {}
        self.items, self.head = [], []
        self.needs = set()
        self.ret = None         # return type of the function being written, None inside closures
        self.loops = 0
        self.src = self.build()

    # -- choices

    def p(self, x):
        return self.r.random() < x

    def pick(self, *weighted):
        return self.r.choices([x for x, _ in weighted], [w for _, w in weighted])[0]

    def fresh(self, prefix):
        self.count += 1
        return f'{prefix}{self.count}'

    def item(self, text):
        self.items.append(text)

    def need(self, name, text):
        if name not in self.needs:
            self.needs.add(name)
            self.head.append(text)

    # -- types

    def ity(self, limit=128, only=None):
        return self.pick(*[(t, w) for t, w in INTS if width(t) <= limit and (only is None or signed(t) == only)])

    def vty(self, d=1):
        kind = self.pick(('int', 55), ('bool', 7), ('opt', 9), ('tup', 7 * d), ('arr', 11 * d), ('st', 8 * bool(self.structs)),
                         ('en', 7 * bool(self.enums)), ('res', 4 * d))
        if kind == 'int':
            return self.ity()
        if kind == 'bool':
            return 'bool'
        if kind == 'opt':
            return ('opt', self.vty(0))
        if kind == 'res':
            return ('res', self.vty(0), 'u8')
        if kind == 'tup':
            return ('tup',) + tuple(self.vty(0) for _ in range(self.r.randint(2, 3)))
        if kind == 'arr':
            return ('arr', self.vty(0) if self.p(.15) else self.ity(), self.r.choice([2, 3, 4, 4, 5, 6, 8, 8]))
        return (kind, self.r.choice(sorted(self.structs if kind == 'st' else self.enums)))

    def name(self, t):
        if isinstance(t, str):
            return t
        k = t[0]
        if k == 'opt':
            return f'Option<{self.name(t[1])}>'
        if k == 'res':
            return f'Result<{self.name(t[1])}, {self.name(t[2])}>'
        if k == 'tup':
            return '(' + ', '.join(self.name(x) for x in t[1:]) + ')'
        if k == 'arr':
            return f'[{self.name(t[1])}; {t[2]}]'
        if k == 'slice':
            return f'[{self.name(t[1])}]'
        return t[1]

    def size(self, t):
        """Most bytes that `emit` writes for a value."""
        if t == 'bool':
            return 1
        if isinstance(t, str):
            return width(t) // 8
        if t[0] in ('opt', 'res'):
            return 1 + max(self.size(x) for x in t[1:])
        if t[0] == 'tup':
            return sum(self.size(x) for x in t[1:])
        if t[0] == 'arr':
            return t[2] * self.size(t[1])
        if t[0] == 'st':
            return sum(self.size(x) for _, x in self.structs[t[1]])
        return 1 + max(sum(self.size(x) for _, x in fs) for _, _, fs in self.enums[t[1]])

    # -- places

    def walk(self, base, place, ty, depth):
        yield place, ty
        if depth == 0 or isinstance(ty, str):
            return
        k = ty[0]
        if k == 'st':
            for f, t in self.structs[ty[1]]:
                yield from self.walk(f'{base}.{f}', f'{base}.{f}', t, depth - 1)
        elif k == 'tup':
            for i, t in enumerate(ty[1:]):
                yield from self.walk(f'{base}.{i}', f'{base}.{i}', t, depth - 1)
        elif k == 'arr':
            yield from self.walk(f'{base}[@{ty[2]}@]', f'{base}[@{ty[2]}@]', ty[1], depth - 1)
        elif k == 'slice':
            n = ty[2] if len(ty) > 2 else f'{base}.len()'  # chunks of a known length
            yield from self.walk(f'{base}[@{n}@]', f'{base}[@{n}@]', ty[1], depth - 1)

    def places(self, want, mut=False):
        return [p for v in self.scope if v.mut or not mut for p, t in self.walk(v.base, v.place, v.ty, 2)
                if (want(t) if callable(want) else t == want)]

    def index(self, n):
        """An index below `n`, a number or the text of a length."""
        for v in self.scope[::-1]:
            if v.ty == 'usize' and self.p(.6):
                return v.base if n.isdigit() and v.bound and v.bound <= int(n) else f'{v.base} % {n}'
        if not n.isdigit():
            return '0' if self.p(.4) else f'{par(self.leaf("u8"))} as usize % {n}'
        if self.p(.35):
            return str(self.r.randrange(int(n)))
        e = par(self.leaf(self.pick(('u8', 3), ('u16', 1))))
        n = int(n)
        return f'({e} & {n - 1}) as usize' if n & n - 1 == 0 and self.p(.6) else f'({e} % {n}) as usize'

    def at(self, place):
        return re.sub(r'@(.*?)@', lambda m: self.index(m[1]), place)

    def place(self, want, mut=False):
        found = self.places(want, mut)
        return self.at(self.r.choice(found[-12:])) if found else None

    # -- integers

    def lit(self, t):
        lo, hi = limits(t)
        v = self.r.choice([0, 1, 1, 2, 3, 5, 7, 10, 16, 0x55, 0x7f, hi, hi, hi - 1, lo, lo + 1, hi // 2 + 1, 100, 1000,
                           0x1234, 0xff, 0x100, self.r.randint(lo, hi), self.r.randint(lo, hi), -1, -7])
        v = min(max(v, lo), hi)
        if v in (lo, hi) and self.p(.5) and v:
            return f'{t}::MAX' if v == hi else f'{t}::MIN'
        return f'{v}{t}' if v < 256 else f'{v:#x}{t}'

    def small(self, t):
        return self.r.choice([k for k in (2, 3, 5, 7, 8, 9, 10, 16, 24, 60, 100, 127, 200, 1000, 10000) if k <= limits(t)[1]])

    def source(self, t):
        w = width(t)
        i = self.r.randrange(15)
        x = f'inp({i})' if w == 8 or self.p(.3) else f'in16({i})'
        native = 'u8' if x[2] == 'p' else 'u16'
        return x if native == t else f'{x} as {t}'

    def leaf(self, t):
        k = self.pick(('place', 60), ('cast', 14), ('input', 16), ('lit', 14), ('index', 4), ('len', 1))
        if k == 'place' and (p := self.place(t)):
            return p
        if k in ('cast', 'place') and (p := self.place(lambda x: is_int(x) and x != t)):
            return f'{p} as {t}'
        if k == 'index':
            for v in self.scope[::-1]:
                if v.ty == 'usize':
                    return f'{v.base} as {t}'
        if k == 'len' and (v := [v for v in self.scope if v.ty[0] in ('arr', 'slice')]):
            return f'{self.r.choice(v).base}.len() as {t}'
        return self.lit(t) if k == 'lit' else self.source(t)

    def int(self, t, d):
        if d <= 0 or self.p(.12):
            return self.leaf(t)
        while True:
            k = self.pick(('wrapping', 14), ('widen', 9), ('masked', 5), ('bits', 12), ('invert', 2), ('shift', 10),
                          ('shift_by', 5), ('rotate', 4), ('div_const', 6), ('div', 3), ('saturating', 7), ('option', 9),
                          ('overflowing', 3), ('minmax', 6), ('abs_diff', 2), ('count', 3), ('bytes', 5), ('pow', 1),
                          ('euclid', 2), ('sign', 3), ('isqrt', .4), ('cast', 8), ('try_from', 2), ('flag', 3),
                          ('choose', 7), ('match_int', 5), ('match_enum', 5), ('call', 9), ('iterate', 10), ('block', 3),
                          ('wrapped', 2), ('result', 2))
            e = getattr(self, 'int_' + k)(t, d - 1)
            if e:
                return e

    def arg(self, t, d):
        return par(self.int(t, d))

    def int_wrapping(self, t, d):
        op = self.pick(('add', 5), ('sub', 4), ('mul', 3 if width(t) < 64 else .5))
        return f'{self.arg(t, d)}.wrapping_{op}({self.int(t, d)})'

    def int_widen(self, t, d):
        op = self.pick(('+', 4), ('-', 2), ('*', 4 if width(t) < 64 else 1))
        fit = [n for n, _ in INTS if width(n) < width(t) and (signed(t) or not signed(n)) and fits(t, n, op)]
        if not fit:
            return None
        n = self.r.choice(fit[-2:])
        a, b = self.int(n, d), self.int(n, d)
        return f'{t}::from({a}) {op} {t}::from({b})' if self.p(.5) else f'({par(a)} as {t}) {op} ({par(b)} as {t})'

    def int_masked(self, t, d):
        a, b, hi = self.arg(t, d), self.arg(t, d), limits(t)[1]
        k = self.r.randrange(4)
        if k == 0:
            m = self.r.choice([1, 3, 7, 15, 31, 63])
            return f'({a} & {m}) {self.r.choice("+*")} {self.r.randint(1, (hi - 63) // 63 or 1)}'
        if k == 1:
            return f'({a} >> 1) + ({b} >> 1)' if not signed(t) else f'{a} / 2 - {b} / 2'
        if k == 2:
            return f'({a} & {hi >> 1:#x}) + ({b} & {hi >> 1:#x})'
        return f'{a} % 10 + {self.r.randint(10, 99)}'

    def int_bits(self, t, d):
        op = self.r.choice('&|^')
        b = self.arg(t, d) if self.p(.6) else self.lit(t)
        return f'{self.arg(t, d)} {op} {par(b)}'

    def int_invert(self, t, d):
        return f'!{self.arg(t, d)}'

    def int_shift(self, t, d):
        w = width(t)
        k = self.r.choice([1, 2, 3, 4, 7, w // 2, w - 1, self.r.randrange(1, w)])
        return f'{self.arg(t, d)} {self.r.choice(["<<", ">>"])} {min(k, w - 1)}'

    def int_shift_by(self, t, d):
        a, n, w = self.arg(t, d), self.arg('u8', d), width(t)
        k = self.r.randrange(4)
        if k == 0:
            return f'{a}.wrapping_sh{self.r.choice("lr")}(u32::from({n}))'
        if k == 1:
            return f'{a}.checked_sh{self.r.choice("lr")}({n} as u32).unwrap_or({self.lit(t)})'
        return f'{a} {self.r.choice(["<<", ">>"])} ({n} & {w - 1})'

    def int_rotate(self, t, d):
        n = str(self.r.randrange(1, width(t))) if self.p(.6) else f'{self.arg("u8", d)} as u32'
        return f'{self.arg(t, d)}.rotate_{self.r.choice(["left", "right"])}({n})'

    def int_div_const(self, t, d):
        return f'{self.arg(t, d)} {self.r.choice("/%")} {self.small(t)}'

    def int_div(self, t, d):
        a, b = self.arg(t, d), self.arg(t, d)
        if signed(t):
            return f'{a}.wrapping_{self.r.choice(["div", "rem"])}({b} | 1)'
        return f'{a} {self.r.choice("/%")} ({b} | 1)'

    def int_saturating(self, t, d):
        op = self.pick(('add', 4), ('sub', 4), ('mul', 1.5 if width(t) < 64 else 0))
        return f'{self.arg(t, d)}.saturating_{op}({self.int(t, d)})'

    def int_option(self, t, d):
        o = par(self.opt(t, d))
        if self.ret and self.ret[0] == 'opt' and self.p(.4):
            return f'{o}?'
        k = self.r.randrange(5)
        if k == 0:
            return f'{o}.unwrap_or_default()'
        if k == 1:
            x = self.fresh('x')
            return f'{o}.map_or({self.leaf(t)}, |{x}| {self.closure([Var(x, t)], t, d)})'
        if k == 2:
            x = self.fresh('x')
            some = self.within([Var(x, t)], lambda: self.int(t, d))
            return f'match {o} {{ Some({x}) => {some}, None => {self.int(t, d)} }}'
        if k == 3:
            x = self.fresh('x')
            some = self.within([Var(x, t)], lambda: self.int(t, d))
            return f'if let Some({x}) = {o} {{ {some} }} else {{ {self.leaf(t)} }}'
        return f'{o}.unwrap_or({self.leaf(t)})'

    def int_result(self, t, d):
        o = par(self.res(t, 'u8', d))
        if self.ret and self.ret[0] == 'res' and self.p(.5):
            return f'{o}?'
        x, e = self.fresh('x'), self.fresh('e')
        ok = self.within([Var(x, t)], lambda: self.int(t, d))
        bad = self.within([Var(e, 'u8')], lambda: self.int(t, d))
        return self.r.choice([f'match {o} {{ Ok({x}) => {ok}, Err({e}) => {bad} }}', f'{o}.unwrap_or({self.leaf(t)})',
                              f'{o}.unwrap_or_else(|{e}| {e} as {t})'])

    def int_overflowing(self, t, d):
        op = self.r.choice(['add', 'sub'] + ['mul'] * (width(t) < 64))
        e = f'{self.arg(t, d)}.overflowing_{op}({self.int(t, d)})'
        if self.p(.5):
            return f'{e}.0'
        v, c = self.fresh('v'), self.fresh('c')
        return f'{{ let ({v}, {c}) = {e}; if {c} {{ {v} ^ {self.lit(t)} }} else {{ {v} }} }}'

    def int_minmax(self, t, d):
        a = self.arg(t, d)
        if self.p(.25):
            lo, hi = sorted(self.r.sample(range(1, 127), 2))
            return f'{a}.clamp({lo}, {hi})'
        if self.p(.2):
            return f'core::cmp::{self.r.choice(["min", "max"])}({a}, {self.int(t, d)})'
        return f'{a}.{self.r.choice(["min", "max"])}({self.int(t, d)})'

    def int_abs_diff(self, t, d):
        if signed(t):
            return None
        n = t if self.p(.5) else 'i' + t[1:]
        return f'{self.arg(n, d)}.abs_diff({self.int(n, d)})'

    def int_count(self, t, d):
        f = self.r.choice(['count_ones', 'leading_zeros', 'trailing_zeros', 'count_zeros', 'leading_ones'])
        return f'{self.arg(self.ity(64), d)}.{f}() as {t}'

    def int_bytes(self, t, d):
        w = width(t)
        k = self.r.randrange(4)
        if w == 8:
            n = self.ity(64)
            c = self.r.choice(['le', 'be'])
            return f'{self.arg(n, d)}.to_{c}_bytes()[{self.r.randrange(width(n) // 8)}]' + (' as i8' if t == 'i8' else '')
        if k == 0:
            return f'{self.arg(t, d)}.swap_bytes()'
        if k == 1:
            return f'{self.arg(t, d)}.reverse_bits()'
        if w > 32:
            return None
        parts = ', '.join(self.leaf('u8') for _ in range(w // 8))
        return f'{t}::from_{self.r.choice(["le", "be"])}_bytes([{parts}])'

    def int_pow(self, t, d):
        return f'{self.arg(t, d)}.wrapping_pow({self.r.randint(2, 5)})' if width(t) <= 32 else None

    def int_euclid(self, t, d):
        return f'{self.arg(t, d)}.{self.r.choice(["rem", "div"])}_euclid({self.small(t)})' if signed(t) else None

    def int_sign(self, t, d):
        if signed(t):
            return f'{self.arg(t, d)}.{self.r.choice(["wrapping_neg", "wrapping_abs", "signum", "saturating_neg"])}()'
        return self.r.choice([f'{self.arg("i" + t[1:], d)}.unsigned_abs()', f'{self.arg(t, d)}.wrapping_neg()'])

    def int_isqrt(self, t, d):
        return f'{self.arg(t, d)}.isqrt()' if t in ('u8', 'u16', 'u32') else None

    def int_cast(self, t, d):
        n = self.ity(64)
        return f'{self.arg(n, d)} as {t}' if n != t else None

    def int_try_from(self, t, d):
        n = self.ity(64)
        lossless = signed(n) == signed(t) and width(n) <= width(t) or not signed(n) and width(n) < width(t)
        return f'{t}::try_from({self.int(n, d)}).unwrap_or({self.lit(t)})' if not lossless else None

    def int_flag(self, t, d):
        b = self.bool(d)
        return f'{t}::from({b})' if self.p(.5) else f'{par(b)} as {t}'

    def int_choose(self, t, d):
        return self.choose(t, d)

    def choose(self, t, d):
        return f'if {self.cond(d)} {{ {self.expr(t, d)} }} else {{ {self.expr(t, d)} }}'

    def cond(self, d):
        """A condition: no struct literal at its top level."""
        b = self.bool(d)
        return par(b) if '{' in b else b

    def int_match_int(self, t, d):
        s = self.r.choice(['u8', 'u8', 'u16', 'i8'])
        arms, at = [], limits(s)[0]
        for _ in range(self.r.randint(2, 4)):
            at += self.r.randint(0, 40)
            k = self.r.randrange(4)
            if k == 0:
                pat, at = f'{at}', at + 1
            elif k == 1:
                pat, at = f'{at} | {at + 2}', at + 3
            else:
                end = at + self.r.randint(1, 60)
                pat, at = f'{at}..={end}', end + 1
            if at > 120:
                break
            arms.append(f'{pat} => {self.int(t, d - 1)}')
        x = self.fresh('n')
        if self.p(.4):
            arms.append(self.within([Var(x, s)], lambda: f'{x} if {self.bool(1)} => {self.int(t, d - 1)}'))
        arms.append(self.within([Var(x, s)], lambda: f'{x} => {self.int(t, d - 1)}') if self.p(.4)
                    else f'_ => {self.int(t, d - 1)}')
        return f'match {self.arg(s, d)} {{ {", ".join(arms)} }}'

    def int_match_enum(self, t, d):
        return self.match_enum(t, d)

    def match_enum(self, t, d):
        if not self.enums:
            return None
        found = [(p, ty) for v in self.scope for p, ty in self.walk(v.base, v.place, v.ty, 1) if ty[0] == 'en']
        if found and self.p(.8):
            p, ty = self.r.choice(found)
            value = self.at(p)
        else:
            ty = ('en', self.r.choice(sorted(self.enums)))
            value = par(self.enum(ty, d))
        arms = []
        variants = self.enums[ty[1]]
        for i, (v, kind, fields) in enumerate(variants):
            if i == len(variants) - 1 and i and self.p(.4):
                arms.append(f'_ => {self.expr(t, d)}')
                break
            names = [Var(self.fresh('f'), x) for _, x in fields]
            if kind == 'unit':
                pat = f'{ty[1]}::{v}'
            elif kind == 'tuple':
                pat = f'{ty[1]}::{v}({", ".join(n.base for n in names)})'
            else:
                pat = f'{ty[1]}::{v} {{ {", ".join(f"{f}: {n.base}" for (f, _), n in zip(fields, names))} }}'
            arms.append(self.within(names, lambda: f'{pat} => {self.expr(t, d)}'))
        return f'match {value} {{ {", ".join(arms)} }}'

    def int_call(self, t, d):
        return self.call(t, d)

    def int_iterate(self, t, d):
        c = self.chain(d)
        k = self.pick(('fold', 5), ('sum', 3 * (width(t) >= 16)), ('count', 1), ('best', 2))
        if k == 'fold':
            a = self.fresh('a')
            body = self.closure([Var(a, t)] + c.vars, t, max(d, 1), must=a)
            return f'{c.text}.fold({self.leaf(t)}, |{a}, {c.pat}| {body})'
        if k == 'sum':
            fit = [n for n, _ in INTS if width(n) <= width(t) - 8 and width(n) <= 32 and (signed(t) or not signed(n))]
            n = self.r.choice(fit)
            body = self.closure(c.vars, n, d)
            return f'{c.text}.map(|{c.pat}| {t}::from({body})).sum::<{t}>()'
        if k == 'count':
            return f'{c.text}.count() as {t}'
        return f'{c.text}.map(|{c.pat}| {self.closure(c.vars, t, d)}).{self.r.choice(["max", "min"])}().unwrap_or({self.lit(t)})'

    def int_block(self, t, d):
        x = self.fresh('v')
        inner = self.within([Var(x, t)], lambda: self.int(t, max(d, 1)))
        return f'{{ let {x} = {self.int(t, d)}; {inner} }}'

    def int_wrapped(self, t, d):
        self.need('Wrapping', 'use core::num::Wrapping;')
        return f'(Wrapping({self.int(t, d)}) {self.r.choice("+-")} Wrapping({self.int(t, d)})).0'

    # -- bool

    def bool(self, d):
        if d <= 0 or self.p(.08):
            p = self.place('bool')
            return p if p and self.p(.6) else f'{par(self.leaf(self.r.choice(["u8", "u16"])))} {self.r.choice(["&", "%"])} 2 == 1'
        d -= 1
        k = self.pick(('cmp', 30), ('logic', 12), ('not', 3), ('matches', 6), ('some', 6), ('contains', 4), ('eq', 6),
                      ('bit', 12), ('ascii', 5), ('any', 8), ('overflow', 3), ('has', 3), ('call', 4))
        if k == 'cmp':
            t = self.ity()
            b = self.arg(t, d) if self.p(.6) else self.lit(t)
            return f'{self.arg(t, d)} {self.r.choice(["<", "<=", ">", ">=", "==", "!="])} {par(b)}'
        if k == 'logic':
            return f'{par(self.bool(d))} {self.r.choice(["&&", "||"])} {par(self.bool(d))}'
        if k == 'not':
            return f'!{par(self.bool(d))}'
        if k == 'matches':
            lo, hi = sorted(self.r.sample(range(256), 2))
            return f'matches!({self.int("u8", d)}, {lo}..={hi})' if lo else f'matches!({self.int("u8", d)}, 0 | {hi})'
        if k == 'some':
            t = self.vty(0)
            o = par(self.opt(t, d))
            if self.p(.5):
                return f'{o}.is_{self.r.choice(["some", "none"])}()'
            x = self.fresh('x')
            return f'{o}.is_some_and(|{x}| {self.closure([Var(x, t)], "bool", d)})'
        if k == 'contains':
            t = self.ity(32)
            lo, hi = sorted(self.r.sample(range(127), 2))
            return f'({lo}..{hi}).contains(&{self.arg(t, d)})'
        if k == 'eq':
            t = self.vty()
            return f'{par(self.expr(t, d))} {self.pick(("==", 4), ("!=", 4), ("<", 1))} {par(self.expr(t, d))}'
        if k == 'bit':
            t = self.ity(32)
            return f'{self.arg(t, d)} & {1 << self.r.randrange(width(t) - 1)} {self.r.choice(["!=", "=="])} 0'
        if k == 'ascii':
            return f'{self.arg("u8", d)}.is_ascii_{self.r.choice(["digit", "uppercase", "alphanumeric", "hexdigit", "graphic"])}()'
        if k == 'any':
            c = self.chain(d)
            return f'{c.text}.{self.r.choice(["any", "all"])}(|{c.pat}| {self.closure(c.vars, "bool", d)})'
        if k == 'overflow':
            t = self.ity(32)
            return f'{self.arg(t, d)}.overflowing_{self.r.choice(["add", "sub", "mul"])}({self.int(t, d)}).1'
        if k == 'has':
            a = [v for v in self.scope if v.ty[0] in ('arr', 'slice') and is_int(v.ty[1])]
            if a:
                a = self.r.choice(a)
                return f'{a.base}.contains(&{self.arg(a.ty[1], d)})'
        return self.call('bool', d) or 'false'

    # -- other types

    def expr(self, t, d):
        if t == 'bool':
            return self.bool(d)
        if isinstance(t, str):
            return self.int(t, d)
        if self.p(.35) and (p := self.place(t)):
            return p
        if d > 0:
            k = self.pick(('build', 60), ('choose', 10), ('call', 15), ('match', 5))
            if k == 'choose':
                return self.choose(t, d - 1)
            e = self.call(t, d - 1) if k == 'call' else self.match_enum(t, d - 1) if k == 'match' else None
            if e:
                return e
        return {'opt': lambda: self.opt(t[1], d), 'res': lambda: self.res(t[1], t[2], d), 'tup': lambda: self.tuple(t, d),
                'arr': lambda: self.array(t, d), 'st': lambda: self.struct(t, d), 'en': lambda: self.enum(t, d)}[t[0]]()

    def tuple(self, t, d):
        if len(t) == 3 and is_int(t[1]) and t[2] == 'bool' and self.p(.7):
            return f'{self.arg(t[1], d)}.overflowing_{self.r.choice(["add", "sub"])}({self.int(t[1], d)})'
        return '(' + ', '.join(self.expr(x, d - 1) for x in t[1:]) + ')'

    def array(self, t, d):
        _, e, n = t
        k = self.pick(('list', 5), ('repeat', 2), ('from_fn', 3), ('map', 3), ('input', 4))
        if k == 'input' and e == 'u8':
            wide = [w for w in ('u16', 'u32', 'u64') if width(w) == 8 * n]
            return f'{self.arg(wide[0], d - 1)}.to_{self.r.choice(["le", "be"])}_bytes()' if wide and self.p(.5) else f'arr::<{n}>()'
        if k == 'repeat':
            return f'[{self.expr(e, 1)}; {n}]'
        if k == 'from_fn' and d > 0:
            i = self.fresh('i')
            return f'core::array::from_fn::<_, {n}, _>(|{i}| {self.closure([Var(i, "usize", bound=n)], e, d - 1)})'
        if k == 'map' and (a := [v for v in self.scope if v.ty[0] == 'arr' and v.ty[2] == n]):
            a, x = self.r.choice(a), self.fresh('x')
            return f'{a.base}.map(|{x}| {self.closure([Var(x, a.ty[1])], e, d - 1)})'
        return '[' + ', '.join(self.expr(e, d - 1 if i == 0 else 0) for i in range(n)) + ']'

    def struct(self, t, d):
        fields = self.structs[t[1]]
        if len(fields) > 1 and self.p(.25) and (p := self.place(t)):
            f, ft = self.r.choice(fields)
            return f'{t[1]} {{ {f}: {self.expr(ft, d - 1)}, ..{p} }}'
        return f'{t[1]} {{ ' + ', '.join(f'{f}: {self.expr(ft, d - 1)}' for f, ft in fields) + ' }'

    def enum(self, t, d):
        v, kind, fields = self.r.choice(self.enums[t[1]])
        if kind == 'unit':
            return f'{t[1]}::{v}'
        values = [self.expr(x, d - 1) for _, x in fields]
        if kind == 'tuple':
            return f'{t[1]}::{v}({", ".join(values)})'
        return f'{t[1]}::{v} {{ {", ".join(f"{f}: {e}" for (f, _), e in zip(fields, values))} }}'

    def opt(self, t, d):
        if d <= 0 or self.p(.1):
            return self.place(('opt', t)) or self.r.choice([f'Some({self.expr(t, 0)})', f'None::<{self.name(t)}>'])
        d -= 1
        while True:
            k = self.pick(('some', 6), ('checked', 14 * is_int(t)), ('get', 8), ('best', 5 * is_int(t)), ('item', 5), ('map', 6),
                          ('then', 6), ('filter', 4), ('call', 8), ('or', 3), ('ok', 2), ('and_then', 3), ('place', 6),
                          ('zip', 3 * (t[0] == 'tup' and len(t) == 3)), ('position', 3 * (t == 'u8')), ('digit', 2 * (t == 'u32')))
            if k == 'some':
                return f'Some({self.expr(t, d)})'
            if k == 'checked':
                op = self.r.choice(['add', 'sub', 'mul', 'div', 'rem'] if width(t) < 64 else ['add', 'sub'])
                return f'{self.arg(t, d)}.checked_{op}({self.int(t, d)})'
            if k in ('get', 'position'):
                want = ('u8' if k == 'position' and self.p(.5) else t)
                a = [v for v in self.scope if v.ty[0] in ('arr', 'slice') and v.ty[1] == want]
                if not a:
                    continue
                a = self.r.choice(a).base
                if k == 'position':
                    x = self.fresh('x')
                    return f'{a}.iter().position(|&{x}| {self.closure([Var(x, want)], "bool", d)}).map(|i| i as u8)'
                return f'{a}.' + self.r.choice([f'get({self.arg("u8", d)} as usize)', 'first()', 'last()']) + '.copied()'
            if k == 'best':
                c = self.chain(d)
                return f'{c.text}.map(|{c.pat}| {self.closure(c.vars, t, d)}).{self.r.choice(["max", "min", "last"])}()'
            if k == 'item':
                c = self.chain(d)
                x, y = self.fresh('x'), self.fresh('y')
                end = [f'nth({self.r.randrange(4)})', 'next()', 'last()']
                end += [f'reduce(|{x}, {y}| {self.closure([Var(x, t), Var(y, t)], t, d)})']
                end += [f'find(|&{x}| {self.closure([Var(x, t)], "bool", d)})'] if t != 'usize' else []
                return f'{c.text}.map(|{c.pat}| {self.closure(c.vars, t, d)}).{self.r.choice(end)}'
            if k in ('map', 'and_then'):
                s, x = self.vty(0), self.fresh('x')
                to = t if k == 'map' else ('opt', t)
                return f'{par(self.opt(s, d))}.{k}(|{x}| {self.closure([Var(x, s)], to, d)})'
            if k == 'then':
                b = par(self.bool(d))
                return f'{b}.then_some({self.expr(t, d)})' if self.p(.5) else f'{b}.then(|| {self.closure([], t, d)})'
            if k == 'filter':
                x = self.fresh('x')
                return f'{par(self.opt(t, d))}.filter(|&{x}| {self.closure([Var(x, t)], "bool", d)})'
            if k == 'or':
                return f'{par(self.opt(t, d))}.or({self.opt(t, d)})'
            if k == 'ok':
                return f'{par(self.res(t, "u8", d))}.ok()'
            if k == 'zip':
                return f'{par(self.opt(t[1], d))}.zip({self.opt(t[2], d)})'
            if k == 'digit':
                return f'({self.arg("u8", d)} as char).to_digit({self.r.choice([10, 16])})'
            e = self.call(('opt', t), d) if k == 'call' else self.place(('opt', t))
            if e:
                return e

    def res(self, t, err, d):
        if d <= 0:
            return self.place(('res', t, err)) or self.r.choice([f'Ok::<{self.name(t)}, {err}>({self.expr(t, 0)})',
                                                                f'Err::<{self.name(t)}, {err}>({self.leaf(err)})'])
        d -= 1
        k = self.pick(('ok_or', 5), ('if', 4), ('call', 5), ('map', 3), ('leaf', 2))
        if k == 'ok_or':
            return f'{par(self.opt(t, d))}.ok_or({self.int(err, d)})'
        if k == 'if':
            return f'if {self.cond(d)} {{ Ok({self.expr(t, d)}) }} else {{ Err({self.int(err, d)}) }}'
        if k == 'map':
            s, x = self.vty(0), self.fresh('x')
            return f'{par(self.res(s, err, d))}.map(|{x}| {self.closure([Var(x, s)], t, d)})'
        return k == 'call' and self.call(('res', t, err), d) or self.res(t, err, 0)

    # -- scopes, closures, calls

    def within(self, vars, f):
        n, m = len(self.scope), len(self.fns)
        self.scope += vars
        result = f()
        del self.scope[n:], self.fns[m:]
        return result

    def hide(self, hidden, f):
        """`f()` without the variables for which `hidden` holds."""
        saved = self.scope[:]
        self.scope[:] = [v for v in saved if not hidden(v)]
        result = f()
        self.scope[:] = saved
        return result

    def freeze(self, text, f):
        """`f()` while `text` borrows the variables it names."""
        named = [v for v in self.scope if v.mut and re.search(rf'\b{v.base.split(".")[0]}\b', text)]
        for v in named:
            v.mut = False
        result = f()
        for v in named:
            v.mut = True
        return result

    def closure(self, vars, t, d, must=None):
        """The body of a closure over `vars`; `must` is a variable it has to use."""
        ret, self.ret = self.ret, None
        for _ in range(20):
            body = self.within(vars, lambda: self.expr(t, d))
            if not must or re.search(rf'\b{must}\b', body):
                break
        else:
            body = f'{must} ^ {par(body)}'
        self.ret = ret
        return body

    def argument(self, t, mode, d):
        """The argument for a parameter that does not need a mutable place."""
        if mode == 'val':
            return self.expr(t, d)
        if t[0] == 'slice':
            a = [v for v in self.scope if v.ty[0] in ('arr', 'slice') and v.ty[1] == t[1]]
            if a:
                a = self.r.choice(a)
                if a.ty[0] == 'arr' and a.ty[2] > 2 and self.p(.3):
                    k = self.r.randrange(1, a.ty[2])
                    return f'&{a.base}[{k}..]' if self.p(.5) else f'&{a.base}[..{k}]'
                return a.base if a.ty[0] == 'slice' else f'&{par(a.place)}'
            return f'&{self.array(("arr", t[1], self.r.randint(2, 5)), 0)}'
        p = [v for v in self.scope if v.ty == t]
        return f'&{par(p[-1].place)}' if p and self.p(.7) else f'&{par(self.expr(t, d))}'

    def call(self, t, d):
        found = [f for f in self.fns if f.ret == t and all(m != 'mut' for _, m in f.params)]
        if not found or self.loops > 2:
            return None
        f = self.r.choice(found)
        f.called = True
        args = [self.argument(ty, mode, d if i == 0 else 0) for i, (ty, mode) in enumerate(f.params)]
        return f'{f.name}({", ".join(args)})'

    # -- iterators

    def source_chain(self, d):
        k = self.pick(('var', 12), ('range', 6), ('closed', 2), ('chunks', 4), ('bytes', 2), ('text', 1.5), ('values', 2),
                      ('successors', 1))
        x = self.fresh('x')
        if k in ('var', 'chunks'):
            a = [v for v in self.scope if v.ty[0] in ('arr', 'slice') and v.ty[1] != 'usize']
            if a:
                a = self.r.choice(a[-5:])
                e = a.ty[1]
                if k == 'var':
                    if a.ty[0] == 'arr' and a.place == a.base and self.p(.15):
                        return Chain(f'{a.base}.into_iter()', x, [Var(x, e)])
                    return Chain(f'{a.base}.iter()', f'&{x}', [Var(x, e)])
                f = self.pick(('chunks', 4), ('chunks_exact', 3), ('windows', 2), ('rchunks', 1))
                n = self.r.choice([2, 2, 3, 4])
                known = ('slice', e, n) if f in ('chunks_exact', 'windows') and self.p(.7) else ('slice', e)
                return Chain(f'{a.base}.{f}({n})', x, [Var(x, known)])
        if k == 'bytes':
            return Chain(f'{self.arg(self.r.choice(["u16", "u32"]), d - 1)}.to_{self.r.choice(["le", "be"])}_bytes().into_iter()',
                         x, [Var(x, 'u8')])
        if k == 'text':
            s = self.r.choice(['OK', 'Hello', 'AT+CWJAP', 'x=12', '0123456789abcdef', 'error:'])
            return self.r.choice([Chain(f'b"{s}".iter()', f'&{x}', [Var(x, 'u8')]),
                                  Chain(f'"{s}".bytes()', x, [Var(x, 'u8')])])
        if k == 'values':
            t = self.ity(32)
            return Chain(f'{self.array(("arr", t, self.r.randint(2, 4)), 0)}.into_iter()', x, [Var(x, t)])
        t = self.r.choice(['u8', 'u8', 'u16'])
        if k == 'successors':
            step = self.closure([Var(x, t)], ('opt', t), 1)
            return Chain(f'core::iter::successors({self.opt(t, 0)}, |&{x}| {step}).take({self.r.randint(2, 6)})', x, [Var(x, t)],
                         back=False, exact=False)
        n = self.r.choice([str(self.r.randint(2, 12)), f'{par(self.leaf(t))} % {self.r.randint(3, 12)}'])
        if k == 'closed':
            return Chain(f'({self.r.randint(0, 2)}..={n})', x, [Var(x, t)]) if not n.isdigit() else Chain(f'(1..={n}{t})', x, [Var(x, t)])
        return Chain(f'(0..{n})' if not n.isdigit() else f'(0..{n}{t})', x, [Var(x, t)])

    def chain(self, d, adapters=None):
        c = self.source_chain(d)
        for _ in range(self.pick((0, 4), (1, 5), (2, 3), (3, 1)) if adapters is None else adapters):
            k = self.pick(('map', 8), ('filter', 6), ('enumerate', 5), ('zip', 5), ('rev', 4), ('skip', 2), ('take', 3),
                          ('step_by', 1.5), ('chain', 1.5), ('take_while', 1), ('skip_while', 1), ('scan', 1), ('filter_map', 2),
                          ('flat_map', 1), ('copied', 2))
            text, back, exact = c.text, c.back, c.exact
            if k == 'map':
                t, x = self.vty(0), self.fresh('x')
                c = Chain(f'{text}.map(|{c.pat}| {self.closure(c.vars, t, d - 1)})', x, [Var(x, t)], back, exact)
            elif k == 'filter':
                c = Chain(f'{text}.filter(|&{c.pat}| {self.closure(c.vars, "bool", d - 1)})', c.pat, c.vars, back, False)
            elif k == 'enumerate':
                i = self.fresh('i')
                c = Chain(f'{text}.enumerate()', f'({i}, {c.pat})', [Var(i, 'usize')] + c.vars, back and exact, exact)
            elif k == 'zip':
                o = self.source_chain(d - 1)
                c = Chain(f'{text}.zip({o.text})', f'({c.pat}, {o.pat})', c.vars + o.vars, back and exact and o.back and o.exact,
                          exact and o.exact)
            elif k == 'rev' and back:
                c = Chain(f'{text}.rev()', c.pat, c.vars, back, exact)
            elif k in ('skip', 'take'):
                c = Chain(f'{text}.{k}({self.r.randint(1, 4)})', c.pat, c.vars, back and exact, exact)
            elif k == 'step_by':
                c = Chain(f'{text}.step_by({self.r.randint(1, 3)})', c.pat, c.vars, back and exact, exact)
            elif k == 'chain' and len(c.vars) == 1 and is_int(t := c.vars[0].ty) and c.pat[0] != '&':
                more = self.array(('arr', t, self.r.randint(1, 3)), 0)
                c = Chain(f'{text}.chain({more})', c.pat, c.vars, back, False)
            elif k in ('take_while', 'skip_while'):
                c = Chain(f'{text}.{k}(|&{c.pat}| {self.closure(c.vars, "bool", d - 1)})', c.pat, c.vars, False, False)
            elif k == 'scan':
                t, s, x = self.ity(32), self.fresh('s'), self.fresh('x')
                body = self.closure([Var(s, t, place=f'*{s}')] + c.vars, t, max(d - 1, 1))
                c = Chain(f'{text}.scan({self.lit(t)}, |{s}, {c.pat}| {{ *{s} = {body}; Some(*{s}) }})', x, [Var(x, t)], False, False)
            elif k == 'filter_map':
                t, x = self.vty(0), self.fresh('x')
                c = Chain(f'{text}.filter_map(|{c.pat}| {self.closure(c.vars, ("opt", t), d - 1)})', x, [Var(x, t)], back, False)
            elif k == 'flat_map':
                t, x = self.ity(32), self.fresh('x')
                body = self.closure(c.vars, ('arr', t, 2), d - 1)
                c = Chain(f'{text}.flat_map(|{c.pat}| -> [{t}; 2] {{ {body} }})', x, [Var(x, t)], back, False)
            elif k == 'copied' and re.fullmatch(r'&\w+', c.pat):
                c = Chain(f'{text}.copied()', c.pat[1:], c.vars, back, exact)
        return c

    # -- statements

    def block(self, n, d, vars=()):
        def body():
            types = [(p, t) for v in self.scope if v.mut for p, t in self.walk(v.base, v.place, v.ty, 2) if is_int(t)][-8:]
            lines, start = [], len(self.scope)
            for _ in range(n):
                lines += self.stmt(d)
            # A result that stays inside the block would be dead code.
            if self.scope[start:] and types:
                p, t = self.r.choice(types)
                p, e = self.at(p), self.used(self.scope[-1], t)
                lines.append(f'{p} = {par(p)}.{self.r.choice(["wrapping_add", "wrapping_sub", "rotate_left(1).wrapping_add"])}({e});')
            return lines
        return indent(self.within(list(vars), body))

    def used(self, v, t):
        """An integer of type `t` that depends on `v`."""
        found = [(p, x) for p, x in self.walk(v.base, v.place, v.ty, 2) if is_int(x) or x == 'bool']
        if found:
            p, x = self.r.choice(found)
            return self.at(p) if x == t else f'{self.at(p)} as {t}'
        if v.ty[0] == 'opt':
            return f'{par(v.place)}.is_some() as {t}'
        if v.ty[0] == 'res':
            return f'{par(v.place)}.is_ok() as {t}'
        if v.ty[0] == 'en':
            name, kind, _ = self.r.choice(self.enums[v.ty[1]])
            return f'matches!({v.place}, {v.ty[1]}::{name}{" { .. }" if kind != "unit" else ""}) as {t}'
        return self.leaf(t)

    def let(self, t=None, d=3, mut=None):
        t = t or self.vty()
        mut = self.p(.5) if mut is None else mut
        x = self.fresh('v')
        e = self.expr(t, d)
        self.scope.append(Var(x, t, mut))
        return [f'let {"mut " if mut else ""}{x}: {self.name(t)} = {e};']

    def mutable(self, want, t):
        """A mutable place of a type that `want` accepts, and the lines that make one of type `t` if there is none."""
        if (p := self.place(want, mut=True)):
            return [], p
        return self.let(t, 2, True), self.scope[-1].place

    def stmt(self, d):
        while True:
            k = self.pick(('let', 24), ('assign', 16), ('update', 14), ('if', 7), ('for', 9 * (d > 0)), ('for_mut', 5 * (d > 0)),
                          ('while', 4 * (d > 0)), ('loop', 4 * (d > 0)), ('match', 5), ('call', 8), ('slice', 5), ('if_let', 4),
                          ('swap', 2), ('return', 2), ('closure', 3), ('let_else', 1), ('destructure', 3), ('option', 2),
                          ('for_each', 1))
            lines = getattr(self, 'st_' + k)(d)
            if lines:
                return lines

    def st_let(self, d):
        return self.let()

    def st_assign(self, d):
        found = [(p, t) for v in self.scope if v.mut for p, t in self.walk(v.base, v.place, v.ty, 2) if t[0] != 'slice']
        if not found:
            return self.let(mut=True)
        p, t = self.r.choice(found[-10:])
        return [f'{self.at(p)} = {self.expr(t, 3)};']

    def st_update(self, d):
        found = [(p, t) for v in self.scope if v.mut for p, t in self.walk(v.base, v.place, v.ty, 2) if is_int(t)]
        if not found:
            return self.let(self.ity(), mut=True)
        p, t = self.r.choice(found[-10:])
        p = self.at(p)
        k = self.r.randrange(5)
        if k <= 1:
            return [f'{p} {self.r.choice("&|^")}= {self.int(t, 2)};']
        if k == 2:
            return [f'{p} {self.r.choice(["<<", ">>"])}= {self.r.randrange(1, width(t))};']
        if k == 3 and not signed(t):
            return [f'{p} {self.r.choice("/%")}= {self.small(t)};']
        q = p if p[0] != '*' else f'({p})'
        return [f'{p} = {q}.{self.r.choice(["wrapping_add", "wrapping_sub", "saturating_add", "wrapping_mul"])}({self.int(t, 2)});']

    def st_if(self, d):
        lines = [f'if {self.cond(2)} {{', *self.block(self.r.randint(1, 2), d - 1)]
        if self.p(.5):
            lines += ['} else {', *self.block(1, d - 1)]
        return lines + ['}']

    def st_if_let(self, d):
        t, x = self.vty(0), self.fresh('x')
        lines = [f'if let Some({x}) = {par(self.opt(t, 2))} {{', *self.block(1, d - 1, [Var(x, t)])]
        return lines + ['}']

    def st_let_else(self, d):
        if not self.ret:
            return None
        t, x = self.vty(0), self.fresh('x')
        o, bad = self.opt(t, 2), self.expr(self.ret, 1)
        self.scope.append(Var(x, t))
        return [f'let Some({x}) = {par(o)} else {{ return {bad}; }};']

    def looped(self, f):
        self.loops += 1
        result = f()
        self.loops -= 1
        return result

    def exits(self, lines):
        """Sometimes a `break` or `continue` in front of the last statement of a loop body."""
        if self.p(.25):
            lines[-1:-1] = [f'    if {self.cond(1)} {{ {self.r.choice(["break", "continue"])}; }}'] if not lines[-1].startswith('    }') else []
        return lines

    def st_for(self, d):
        if self.loops > 1:
            return None
        k = self.r.randrange(3)
        if k == 0:
            i, n = self.fresh('i'), self.r.randint(2, 8)
            head, vars = f'for {i} in 0..{n} {{', [Var(i, 'usize', bound=n)]
        else:
            c = self.chain(1)
            head, vars = f'for {c.pat} in {c.text} {{', c.vars
        body = self.freeze(head, lambda: self.looped(lambda: self.block(self.r.randint(1, 2), d - 1, vars)))
        return [head, *self.within(vars, lambda: self.exits(body)), '}']

    def st_for_mut(self, d):
        a = [v for v in self.scope if v.mut and v.ty[0] in ('arr', 'slice')]
        if not a or self.loops > 1:
            return None
        a = self.r.choice(a)
        x, i, y = self.fresh('x'), self.fresh('i'), self.fresh('y')
        return self.hide(lambda v: v is a, lambda: self.for_mut(d, a, x, i, y))

    def for_mut(self, d, a, x, i, y):
        item = Var(x, a.ty[1], True, place=f'*{x}')
        k = self.r.randrange(3)
        if k == 0:
            head, vars = f'for {x} in {a.base}.iter_mut() {{', [item]
        elif k == 1:
            head, vars = f'for ({i}, {x}) in {a.base}.iter_mut().enumerate() {{', [Var(i, 'usize'), item]
        else:
            o = self.source_chain(1)
            head, vars = f'for ({x}, {o.pat}) in {a.base}.iter_mut().zip({o.text}) {{', [item] + o.vars
        body = self.looped(lambda: self.within(vars, lambda: [f'    *{x} = {self.expr(a.ty[1], 2)};']))
        if self.p(.3):
            body += self.freeze(head, lambda: self.looped(lambda: self.block(1, 0, vars)))
        return [head, *body, '}']

    def st_for_each(self, d):
        a = [v for v in self.scope if v.mut and v.ty[0] in ('arr', 'slice')]
        if not a:
            return None
        a, x = self.r.choice(a), self.fresh('x')
        body = self.hide(lambda v: v is a, lambda: self.closure([Var(x, a.ty[1], place=f'*{x}')], a.ty[1], 2))
        return [f'{a.base}.iter_mut().for_each(|{x}| *{x} = {body});']

    def st_while(self, d):
        if self.loops > 1:
            return None
        n = self.fresh('n')
        t = self.ity(32, only=False)
        if self.p(.5):
            start = f'{self.arg(t, 1)} & {self.r.choice([3, 7, 15])}'
            step, test = f'{n} -= 1;', f'{n} {self.r.choice(["> 0", "!= 0"])}'
        else:
            start = self.int(t, 2)
            step, test = f'{n} >>= {self.r.choice([1, 2, 4])};', f'{n} != 0'
        body = self.looped(lambda: self.block(self.r.randint(1, 2), d - 1, [Var(n, t)]))
        where = [f'    {step}', *body] if self.p(.5) or any('continue' in l for l in body) else [*body, f'    {step}']
        return [f'let mut {n}: {t} = {start};', f'while {test} {{', *where, '}']

    def st_loop(self, d):
        if self.loops > 1:
            return None
        n, x, t = self.fresh('n'), self.fresh('v'), self.vty(0)
        label = f"'{self.fresh('l')}: " if self.p(.3) else ''
        ret, self.ret = self.ret, None
        vars = [Var(n, 'u8')]
        body = self.looped(lambda: self.block(1, d - 1, vars))
        end = self.within(vars, lambda: f'    if {n} > {self.r.randint(1, 8)} || {par(self.bool(1))} {{ break {label[:-2] + " " if label else ""}{self.expr(t, 1)}; }}')
        self.ret = ret
        self.scope.append(Var(x, t))
        return [f'let mut {n} = 0u8;', f'let {x}: {self.name(t)} = {label}loop {{', f'    {n} += 1;', end, *body, '};']

    def st_match(self, d):
        if not self.enums or not self.p(.7):
            t = self.r.choice(['u8', 'u8', 'u16', 'bool'])
            if t == 'bool':
                a, b = self.ity(16), self.ity(16)
                return [f'match ({self.int(a, 1)}, {self.bool(1)}) {{', f'    ({self.lit(a)}, _) => {{', *indent(self.block(1, d - 1)),
                        '    }', '    (_, true) => {', *indent(self.block(1, d - 1)), '    }', '    _ => {}', '}']
            lines, at = [f'match {self.arg(t, 2)} {{'], 0
            for _ in range(self.r.randint(2, 5)):
                lo = at + self.r.randint(0, 20)
                at = lo + self.r.choice([0, 0, 1, 15])
                lines += [f'    {lo}{f"..={at}" if at > lo else ""} => {{', *indent(self.block(1, d - 1)), '    }']
                at += 1
            return lines + ['    _ => {', *indent(self.block(1, 0)), '    }', '}']
        e = ('en', self.r.choice(sorted(self.enums)))
        value = self.place(e) or par(self.enum(e, 2))
        lines = [f'match {value} {{']
        for v, kind, fields in self.enums[e[1]]:
            names = [Var(self.fresh('f'), x) for _, x in fields]
            pat = {'unit': '', 'tuple': f'({", ".join(n.base for n in names)})',
                   'struct': f' {{ {", ".join(f"{f}: {n.base}" for (f, _), n in zip(fields, names))} }}'}[kind]
            lines += [f'    {e[1]}::{v}{pat} => {{', *indent(self.block(1, d - 1, names)), '    }']
        return lines + ['}']

    def st_call(self, d):
        found = [f for f in self.fns if any(m == 'mut' for _, m in f.params)]
        return self.call_with_places(self.r.choice(found)) if found and self.loops < 2 else None

    def call_with_places(self, f):
        """Calls `f` with `&mut` to variables. The result is the last variable of the scope."""
        f.called = True
        lines, args, taken = [], [], []
        for t, mode in f.params:
            if mode != 'mut':
                args.append(None)
                continue
            fits = [v for v in self.scope if v.mut and v not in taken and
                    (v.ty == t or t[0] == 'slice' and v.ty[0] in ('arr', 'slice') and v.ty[1] == t[1])]
            if not fits:
                make = ('arr', t[1], self.r.randint(2, 6)) if t[0] == 'slice' else t
                lines += self.let(make, 1, True)
                fits = [self.scope[-1]]
            v = self.r.choice(fits)
            taken.append(v)
            args.append(v.base if v.place != v.base or v.ty[0] == 'slice' else f'&mut {v.base}')
        args = self.hide(lambda v: v in taken, lambda: [a or self.argument(t, m, 1) for a, (t, m) in zip(args, f.params)])
        x = self.fresh('v')
        self.scope.append(Var(x, f.ret))
        return lines + [f'let {x}: {self.name(f.ret)} = {f.name}({", ".join(args)});']

    def st_slice(self, d):
        a = [v for v in self.scope if v.mut and v.ty[0] in ('arr', 'slice')]
        if not a:
            return self.let(('arr', self.ity(32), self.r.randint(3, 8)), 2, True)
        a = self.r.choice(a)
        n = str(a.ty[2]) if a.ty[0] == 'arr' else f'{a.base}.len()'
        k = self.pick(('fill', 3), ('swap', 5), ('reverse', 3), ('rotate', 2), ('sort', 2 * is_int(a.ty[1])), ('copy', 3), ('split', 3))
        if k == 'fill':
            return [f'{a.base}.fill({self.hide(lambda v: v is a, lambda: self.expr(a.ty[1], 1))});']
        if k == 'swap':
            i, j = self.hide(lambda v: v is a, lambda: (self.index(n), self.index(n)))
            return [f'{a.base}.swap({i}, {j});']
        if k == 'reverse':
            return [f'{a.base}.reverse();']
        if k == 'rotate':
            return [f'{a.base}.rotate_{self.r.choice(["left", "right"])}({self.hide(lambda v: v is a, lambda: self.index(n))});']
        if k == 'sort':
            return [f'{a.base}.sort_unstable();']
        if k == 'copy':
            if a.ty[0] == 'arr':
                return [f'{a.base}.copy_from_slice(&{self.hide(lambda v: v is a, lambda: self.array(a.ty, 0))});']
            return [f'{a.base}[..1].copy_from_slice(&[{self.hide(lambda v: v is a, lambda: self.expr(a.ty[1], 0))}]);']
        l, r = self.fresh('l'), self.fresh('r')
        if a.ty[0] == 'arr':
            return [f'let ({l}, {r}) = {a.base}.split_at_mut({self.r.randrange(1, a.ty[2])});',
                    f'core::mem::swap(&mut {l}[0], &mut {r}[0]);']
        return [f'if let [{l}, .., {r}] = {a.base} {{', f'    core::mem::swap({l}, {r});', '}']


    def st_swap(self, d):
        t = self.ity()
        first, p = self.mutable(lambda x: x == t, t)
        x, start = self.fresh('v'), self.leaf(t)
        self.scope.append(Var(x, t, True))
        k = self.r.randrange(3)
        if k == 0:
            return first + [f'let mut {x}: {t} = {start};', f'core::mem::swap(&mut {p}, &mut {x});']
        return first + [f'let mut {x}: {t} = core::mem::{"take" if k == 1 else "replace"}(&mut {p}{"" if k == 1 else ", " + self.lit(t)});']

    def st_option(self, d):
        t = self.vty(0)
        first, p = self.mutable(lambda x: x == ('opt', t), ('opt', t))
        x = self.fresh('v')
        call = self.r.choice(['take()', f'replace({self.lit(t) if is_int(t) else self.expr(t, 0) if t == "bool" else self.build_plain(t)})'])
        self.scope.append(Var(x, ('opt', t)))
        return first + [f'let {x}: {self.name(("opt", t))} = {par(p)}.{call};']

    def build_plain(self, t):
        """A value of `t` that reads no variable."""
        scope, self.scope = self.scope, []
        e = self.expr(t, 0)
        self.scope = scope
        return e

    def st_return(self, d):
        return [f'if {self.cond(2)} {{', f'    return {self.expr(self.ret, 1)};', '}'] if self.ret else None

    def st_closure(self, d):
        params = [self.ity(32) for _ in range(self.r.randint(1, 2))]
        ret, f = self.vty(0), self.fresh('f')
        names = [Var(self.fresh('x'), t) for t in params]
        body = self.hide(lambda v: v.exclusive, lambda: self.closure(names, ret, 2))
        self.fns.append(Fn(f, [(t, 'val') for t in params], ret))
        return [f'let {f} = move |{", ".join(f"{v.base}: {v.ty}" for v in names)}| -> {self.name(ret)} {{ {body} }};']

    def st_destructure(self, d):
        found = [(p, t) for v in self.scope for p, t in self.walk(v.base, v.place, v.ty, 1) if t[0] in ('tup', 'arr', 'slice')]
        if not found:
            return None
        p, t = self.r.choice(found)
        p = self.at(p)
        if t[0] == 'tup':
            names = [Var(self.fresh('v'), x) for x in t[1:]]
            self.scope += names
            return [f'let ({", ".join(v.base for v in names)}) = {p};']
        a, x = self.fresh('v'), self.fresh('x')
        if t[0] == 'arr':
            self.scope.append(Var(a, t[1]))
            rest = self.fresh('rest')
            if t[2] > 1:
                self.scope.append(Var(rest, ('arr', t[1], t[2] - 1)))
            return [f'let [{a}, {rest} @ ..] = {p};'] if t[2] > 1 else [f'let [{a}] = {p};']
        e, other = self.within([Var(x, t[1])], lambda: self.expr(t[1], 1)), self.expr(t[1], 0)
        self.scope.append(Var(a, t[1]))
        return [f'let {a} = match &{par(p)}[..] {{', f'    [{x}] => {{ let {x} = *{x}; {e} }}', f'    [.., {x}] => *{x},',
                f'    _ => {other},', '};']

    # -- items

    def make_struct(self):
        n = self.fresh('S')
        fields = [(f'a{i}', self.vty(0) if self.p(.6) else self.vty(.6)) for i in range(self.r.randint(1, 4))]
        self.structs[n] = fields
        self.item('#[derive(Clone, Copy, PartialEq, PartialOrd)]\nstruct %s {\n%s}\n' %
                  (n, ''.join(f'    {f}: {self.name(t)},\n' for f, t in fields)))

    def make_enum(self):
        n = self.fresh('E')
        variants = []
        for v in 'ABCDE'[:self.r.randint(2, 5)]:
            kind = self.pick(('unit', 4), ('tuple', 4), ('struct', 2))
            fields = [] if kind == 'unit' else [(f'b{i}', self.vty(0) if self.p(.8) else self.vty(.4)) for i in range(self.r.randint(1, 2))]
            variants.append((v, kind, fields))
        text = ''.join('    ' + v + ('' if k == 'unit' else '(' + ', '.join(self.name(t) for _, t in fs) + ')' if k == 'tuple' else
                                    ' { ' + ', '.join(f'{f}: {self.name(t)}' for f, t in fs) + ' }') + ',\n' for v, k, fs in variants)
        self.item(f'#[derive(Clone, Copy, PartialEq, PartialOrd)]\nenum {n} {{\n{text}}}\n')
        self.enums[n] = variants

    def make_table(self):
        n, t, k = self.fresh('T'), self.ity(32), self.r.choice([4, 8, 8, 16])
        if self.p(.3):
            values = f'{{\n    let mut t = [0{t}; {k}];\n    let mut i = 0;\n    while i < {k} {{\n        t[i] = (i as {t}).wrapping_mul({self.lit(t)}) ^ {self.lit(t)};\n        i += 1;\n    }}\n    t\n}}'
        else:
            values = f'[{", ".join(self.lit(t) for _ in range(k))}]'
        self.item(f'{self.r.choice(["const", "static"])} {n}: [{t}; {k}] = {values};\n')
        self.globals.append(Var(n, ('arr', t, k)))

    def make_state(self):
        self.need('Global', 'use core::cell::Cell;\nstruct Global<T>(Cell<T>);\n// One thread, no interrupts.\nunsafe impl<T> Sync for Global<T> {}')
        n, t = self.fresh('G'), self.ity(32)
        self.item(f'static {n}: Global<{t}> = Global(Cell::new({self.lit(t)}));\n')
        self.globals.append(Var(f'{n}.0.get()', t))
        f, x = self.fresh('bump'), 'x'
        body = self.within([Var(x, t), Var('old', t)], lambda: self.int(t, 2))
        self.item(f'fn {f}({x}: {t}) -> {t} {{\n    let old = {n}.0.get();\n    {n}.0.set({body});\n    old\n}}\n')
        self.fns.append(Fn(f, [(t, 'val')], t))

    def params(self, receiver=None):
        out, vars = [], []
        for _ in range(self.r.randint(0 if receiver else 1, 3)):
            x = self.fresh('p')
            k = self.pick(('val', 9), ('slice', 4), ('ref', 2), ('mut', 3), ('mut_slice', 2))
            if k == 'val':
                t, mode, text = self.vty(), 'val', '{}'
            elif k == 'slice':
                t, mode, text = ('slice', self.ity(32)), 'ref', '&{}'
            elif k == 'ref':
                t, mode, text = self.vty(), 'ref', '&{}'
            elif k == 'mut':
                t, mode, text = self.vty(), 'mut', '&mut {}'
            else:
                t, mode, text = ('slice', self.ity(32)), 'mut', '&mut {}'
            out.append((x, t, mode, text.format(self.name(t))))
            vars.append(Var(x, t, mode == 'mut', x if mode == 'val' or t[0] == 'slice' else f'*{x}'))
        return out, vars

    def body(self, vars, ret, n, d=1):
        def write():
            self.ret = ret
            lines = []
            for _ in range(n):
                lines += self.stmt(d)
            tail = self.expr(ret, 3)
            self.ret = None
            return lines + [tail]
        return indent(self.within(self.globals + vars, write))

    def many_params(self):
        """More parameters than registers hold."""
        vars = [Var(self.fresh('p'), self.ity(32) if self.p(.15) else 'u8') for _ in range(self.r.randint(8, 13))]
        return [(v.place, v.ty, 'val', self.name(v.ty)) for v in vars], vars

    def make_fn(self):
        f = self.fresh('f')
        params, vars = self.many_params() if self.p(.2) else self.params()
        ret = self.vty()
        body = self.body(vars, ret, self.r.randint(0, 3))
        inline = '#[inline(never)]\n' if self.p(.6) else ''
        self.item(f'{inline}fn {f}({", ".join(f"{x}: {text}" for x, _, _, text in params)}) -> {self.name(ret)} {{\n' + '\n'.join(body) + '\n}\n')
        self.fns.append(Fn(f, [(t, m) for _, t, m, _ in params], ret))

    def make_recursive(self):
        f, t = self.fresh('r'), self.ity(32)
        n, a, v = Var('n', 'u8'), Var('acc', t), Var('v', t)
        # Small, and at most three levels deep: every level takes its locals from the 128 to 256 bytes of internal RAM.
        before = self.within([n, a], lambda: self.int(t, 1))
        after = self.within([n, a, v], lambda: self.int(t, 1))
        self.item(f'#[inline(never)]\nfn {f}(n: u8, acc: {t}) -> {t} {{\n    if n == 0 {{\n        return acc;\n    }}\n'
                  f'    let v = {f}(n - 1, {before});\n    {after}\n}}\n')
        g = self.fresh('call')
        self.item(f'fn {g}(n: u8, acc: {t}) -> {t} {{\n    {f}(n & 3, acc)\n}}\n')
        self.fns.append(Fn(g, [('u8', 'val'), (t, 'val')], t))

    def make_trait(self):
        """A trait, its implementations, and functions that use it by static and by dynamic dispatch."""
        n, a, b = self.fresh('Dev'), self.ity(32), self.ity(32)
        default = self.within([Var('x', a)], lambda: self.expr(b, 1))
        self.item(f'trait {n} {{\n    fn step(&mut self, x: {a}) -> {b};\n    fn peek(&self, x: {a}) -> {b} {{\n        {default}\n    }}\n}}\n')
        for s in self.r.sample(sorted(self.structs), min(len(self.structs), self.r.randint(1, 3))):
            own = [Var(f'self.{f}', t, True) for f, t in self.structs[s]]
            step = self.body(own + [Var('x', a)], b, self.r.randint(1, 2), 0)
            peek = ''
            if self.p(.6):
                own = [Var(f'self.{f}', t) for f, t in self.structs[s]]
                peek = f'    fn peek(&self, x: {a}) -> {b} {{\n' + '\n'.join(indent(self.body(own + [Var('x', a)], b, 0))) + '\n    }\n'
            self.item(f'impl {n} for {s} {{\n    fn step(&mut self, x: {a}) -> {b} {{\n' + '\n'.join(indent(step)) + f'\n    }}\n{peek}}}\n')
            g = self.fresh('run')
            how = self.pick(('dyn', 1), ('gen', 1))
            head = f'fn {g}(d: &mut dyn {n}, x: {a}) -> {b}' if how == 'dyn' else f'fn {g}<D: {n}>(d: &mut D, x: {a}) -> {b}'
            self.item(f'#[inline(never)]\n{head} {{\n    let y = d.step(x);\n    y ^ d.peek(x)\n}}\n')
            self.fns.append(Fn(g, [(('st', s), 'mut'), (a, 'val')], b))
        names = [s for s in self.structs if any(f'impl {n} for {s} ' in i for i in self.items)]
        if len(names) > 1:
            g, (s1, s2) = self.fresh('all'), names[:2]
            self.item(f'fn {g}(d1: &mut {s1}, d2: &mut {s2}, x: {a}) -> {b} {{\n    let devices: [&mut dyn {n}; 2] = [d1, d2];\n    let mut y = 0;\n'
                      f'    for d in devices {{\n        y = d.step(x) ^ (y >> 1);\n    }}\n    y\n}}\n')
            self.fns.append(Fn(g, [(('st', s1), 'mut'), (('st', s2), 'mut'), (a, 'val')], b))

    def make_methods(self):
        s = self.r.choice(sorted(self.structs))
        for _ in range(self.r.randint(1, 2)):
            m, ret, mut = self.fresh('m'), self.vty(), self.p(.5)
            params, vars = self.params(True)
            own = [Var(f'self.{f}', t, mut) for f, t in self.structs[s]]
            body = self.body(own + vars, ret, self.r.randint(0, 2))
            sig = ''.join(f', {x}: {text}' for x, _, _, text in params)
            self.item(f'impl {s} {{\n    fn {m}(&{"mut " if mut else ""}self{sig}) -> {self.name(ret)} {{\n' + '\n'.join(indent(body)) + '\n    }\n}\n')
            self.fns.append(Fn(f'{s}::{m}', [(('st', s), 'mut' if mut else 'ref')] + [(t, k) for _, t, k, _ in params], ret))

    def make_idiom(self):
        k = self.r.choice(['crc', 'ring', 'tlv', 'state', 'hex', 'bcd', 'generic_max', 'generic_fold', 'const_generic', 'fixed',
                           'bits', 'apply', 'drop', 'table_search', 'parse'])
        f = self.fresh(k)
        if k == 'crc':
            t = self.r.choice(['u8', 'u16', 'u16', 'u32'])
            self.item(f'fn {f}(data: &[u8]) -> {t} {{\n    let mut crc = {t}::MAX;\n    for &b in data {{\n        crc ^= b as {t};\n        for _ in 0..8 {{\n'
                      f'            crc = if crc & 1 != 0 {{ (crc >> 1) ^ {self.r.choice(CRC[t])} }} else {{ crc >> 1 }};\n        }}\n    }}\n    !crc\n}}\n')
            self.fns.append(Fn(f, [(('slice', 'u8'), 'ref')], t))
        elif k == 'ring':
            q, n, t = self.fresh('Ring'), self.r.choice([2, 3, 4, 8]), self.ity(32)
            wrap = '(self.head + self.len) as usize % N' if n & n - 1 else '((self.head + self.len) & (N as u8 - 1)) as usize'
            self.item(f'struct {q}<const N: usize> {{\n    buf: [{t}; N],\n    head: u8,\n    len: u8,\n}}\nimpl<const N: usize> {q}<N> {{\n'
                      f'    fn push(&mut self, v: {t}) -> Result<(), {t}> {{\n        if self.len as usize == N {{\n            return Err(v);\n        }}\n'
                      f'        self.buf[{wrap}] = v;\n        self.len += 1;\n        Ok(())\n    }}\n'
                      f'    fn pop(&mut self) -> Option<{t}> {{\n        if self.len == 0 {{\n            return None;\n        }}\n'
                      f'        let v = self.buf[self.head as usize];\n        self.head = (self.head + 1) % N as u8;\n        self.len -= 1;\n        Some(v)\n    }}\n}}\n')
            self.item(f'fn {f}(xs: &[{t}], ops: u8) -> {t} {{\n    let mut q = {q}::<{n}> {{ buf: [0; {n}], head: 0, len: 0 }};\n    let mut acc: {t} = 1;\n'
                      f'    for (i, &x) in xs.iter().enumerate() {{\n        if q.push(x).is_err() {{\n            acc = acc.rotate_left(1);\n        }}\n'
                      f'        if ops >> (i & 7) & 1 != 0 {{\n            if let Some(v) = q.pop() {{\n                acc = acc.wrapping_mul(3) ^ v;\n            }}\n        }}\n    }}\n'
                      f'    while let Some(v) = q.pop() {{\n        acc = acc.wrapping_sub(v);\n    }}\n    acc\n}}\n')
            self.fns.append(Fn(f, [(('slice', t), 'ref'), ('u8', 'val')], t))
        elif k == 'tlv':
            i = self.fresh('Tlv')
            self.item(f"struct {i}<'a> {{\n    rest: &'a [u8],\n}}\nimpl<'a> Iterator for {i}<'a> {{\n    type Item = (u8, &'a [u8]);\n"
                      "    fn next(&mut self) -> Option<Self::Item> {\n        let (&tag, rest) = self.rest.split_first()?;\n        let (&len, rest) = rest.split_first()?;\n"
                      "        let len = (len & 3) as usize;\n        let value = rest.get(..len)?;\n        self.rest = &rest[len..];\n        Some((tag, value))\n    }\n}\n")
            self.item(f'fn {f}(data: &[u8]) -> u16 {{\n    {i} {{ rest: data }}.fold(0u16, |a, (tag, v)| {{\n        v.iter().fold(a.rotate_left(3) ^ tag as u16, |a, &b| a.wrapping_add(b as u16))\n    }})\n}}\n')
            self.fns.append(Fn(f, [(('slice', 'u8'), 'ref')], 'u16'))
        elif k == 'state':
            e = self.fresh('State')
            self.item(f'#[derive(Clone, Copy, PartialEq)]\nenum {e} {{\n    Idle,\n    Head(u8),\n    Data {{ left: u8, sum: u8 }},\n    Done(u8),\n}}\nimpl {e} {{\n'
                      f'    fn next(self, b: u8) -> Self {{\n        match self {{\n            {e}::Idle if b & 1 == 1 => {e}::Head(b),\n            {e}::Idle => {e}::Idle,\n'
                      f'            {e}::Head(h) if b == 0 => {e}::Done(h),\n            {e}::Head(h) => {e}::Data {{ left: b & 3, sum: h }},\n'
                      f'            {e}::Data {{ left: 0, sum }} => {e}::Done(sum.wrapping_add(b)),\n'
                      f'            {e}::Data {{ left, sum }} => {e}::Data {{ left: left - 1, sum: sum ^ b }},\n            {e}::Done(_) => self,\n        }}\n    }}\n}}\n')
            self.item(f'fn {f}(data: &[u8]) -> Option<u8> {{\n    let mut s = {e}::Idle;\n    for &b in data {{\n        s = s.next(b);\n    }}\n'
                      f'    match s {{\n        {e}::Done(x) | {e}::Head(x) => Some(x),\n        {e}::Data {{ sum, .. }} => Some(!sum),\n        {e}::Idle => None,\n    }}\n}}\n')
            self.fns.append(Fn(f, [(('slice', 'u8'), 'ref')], ('opt', 'u8')))
        elif k == 'hex':
            self.item(f"fn {f}(v: u8) -> [u8; 2] {{\n    let digit = |n: u8| match n {{\n        0..=9 => b'0' + n,\n        _ => b'a' + n - 10,\n    }};\n    [digit(v >> 4), digit(v & 15)]\n}}\n")
            self.fns.append(Fn(f, [('u8', 'val')], ('arr', 'u8', 2)))
        elif k == 'bcd':
            t = self.r.choice(['u16', 'u32'])
            self.item(f"fn {f}(mut v: {t}) -> [u8; 5] {{\n    let mut out = [b' '; 5];\n    for d in out.iter_mut().rev() {{\n        *d = b'0' + (v % 10) as u8;\n        v /= 10;\n"
                      "        if v == 0 {\n            break;\n        }\n    }\n    out\n}\n")
            self.fns.append(Fn(f, [(t, 'val')], ('arr', 'u8', 5)))
        elif k == 'generic_max':
            t = self.ity()
            self.item(f'fn {f}<T: PartialOrd + Copy>(xs: &[T]) -> Option<(u8, T)> {{\n    let mut best: Option<(u8, T)> = None;\n    for (i, &x) in xs.iter().enumerate() {{\n'
                      '        match best {\n            Some((_, b)) if x <= b => {}\n            _ => best = Some((i as u8, x)),\n        }\n    }\n    best\n}\n')
            for t in {t, self.ity(32)}:
                self.fns.append(Fn(f, [(('slice', t), 'ref')], ('opt', ('tup', 'u8', t))))
        elif k == 'generic_fold':
            self.item(f'fn {f}<T: Copy + Into<u32>>(xs: &[T], seed: u32) -> u32 {{\n    xs.iter().fold(seed, |a, &x| a.rotate_left({self.r.randint(1, 13)}) ^ x.into())\n}}\n')
            for t in ('u8', 'u16'):
                self.fns.append(Fn(f, [(('slice', t), 'ref'), ('u32', 'val')], 'u32'))
        elif k == 'const_generic':
            self.item(f'#[inline(never)]\nfn {f}<const N: usize>(mut a: [u8; N], b: [u8; N]) -> [u8; N] {{\n    for i in 0..N {{\n        a[i] = a[i].wrapping_sub(b[N - 1 - i]);\n    }}\n    a\n}}\n')
            for n in self.r.sample([2, 3, 4, 6, 8], 2):
                self.fns.append(Fn(f, [(('arr', 'u8', n), 'val')] * 2, ('arr', 'u8', n)))
        elif k == 'fixed':
            q = self.fresh('Q')
            self.item(f'#[derive(Clone, Copy)]\nstruct {q}(i16);\nimpl core::ops::Mul for {q} {{\n    type Output = {q};\n    fn mul(self, o: {q}) -> {q} {{\n'
                      f'        {q}(((self.0 as i32 * o.0 as i32) >> 8) as i16)\n    }}\n}}\nimpl core::ops::AddAssign for {q} {{\n    fn add_assign(&mut self, o: {q}) {{\n'
                      f'        self.0 = self.0.saturating_add(o.0);\n    }}\n}}\n')
            self.item(f'fn {f}(x: i16, y: i16) -> i16 {{\n    let mut a = {q}(x);\n    a += {q}(y) * {q}(0x{self.r.randint(16, 0x7ff):x});\n    a += a * a;\n    a.0\n}}\n')
            self.fns.append(Fn(f, [('i16', 'val')] * 2, 'i16'))
        elif k == 'bits':
            t = self.r.choice(['u8', 'u16', 'u32'])
            self.item(f'fn {f}(reg: &mut {t}, at: u8, width: u8, v: {t}) -> {t} {{\n    let at = at % {width(t) - 4};\n    let mask = ((1 as {t}) << (width & 3) << 1) - 1;\n'
                      f'    let old = (*reg >> at) & mask;\n    *reg = (*reg & !(mask << at)) | ((v & mask) << at);\n    old\n}}\n')
            self.fns.append(Fn(f, [(t, 'mut'), ('u8', 'val'), ('u8', 'val'), (t, 'val')], t))
        elif k == 'apply':
            a, b = self.ity(32), self.ity(32)
            g = self.fresh('wrap')
            how = self.pick((f'fn {f}<F: Fn({a}) -> {b}>(f: F, x: {a}) -> {b}', 3), (f'fn {f}(f: &dyn Fn({a}) -> {b}, x: {a}) -> {b}', 1),
                            (f'fn {f}(f: fn({a}) -> {b}, x: {a}) -> {b}', 1))
            body = self.within(list(self.globals), lambda: self.closure([Var('z', a)], b, 2))
            self.item(f'#[inline(never)]\n{how} {{\n    f(x) ^ f(!x)\n}}\nfn {g}(x: {a}) -> {b} {{\n    {f}({"&" if "dyn" in how else ""}|z| {body}, x)\n}}\n')
            self.fns.append(Fn(g, [(a, 'val')], b))
        elif k == 'drop':
            g = self.fresh('Guard')
            self.item(f'struct {g}<\'a>(&\'a mut u8, u8);\nimpl Drop for {g}<\'_> {{\n    fn drop(&mut self) {{\n        *self.0 = self.0.wrapping_mul(5) ^ self.1;\n    }}\n}}\n')
            self.item(f'fn {f}(log: &mut u8, x: u8) -> u8 {{\n    let a = {g}(log, x);\n    if x & 1 == 0 {{\n        let _b = {g}(&mut *a.0, 7);\n        return x >> 1;\n    }}\n    x.wrapping_add(a.1)\n}}\n'
                      .replace('let a =', 'let mut a =').replace('&mut *a.0', 'a.0'))
            self.fns.append(Fn(f, [('u8', 'mut'), ('u8', 'val')], 'u8'))
        elif k == 'table_search':
            t = self.r.choice(['u8', 'u16'])
            keys = sorted(self.r.sample(range(1, 250), 6))
            self.item(f'static {f.upper()}: [({t}, i16); 6] = [{", ".join(f"({x}, {self.r.randint(-900, 900)})" for x in keys)}];\n'
                      f'fn {f}(key: {t}) -> Result<i16, u8> {{\n    match {f.upper()}.binary_search_by_key(&key, |&(k, _)| k) {{\n        Ok(i) => Ok({f.upper()}[i].1),\n        Err(i) => Err(i as u8),\n    }}\n}}\n')
            self.fns.append(Fn(f, [(t, 'val')], ('res', 'i16', 'u8')))
        elif k == 'parse':
            self.item(f"fn {f}(s: &[u8]) -> Result<u16, u8> {{\n    let mut v = 0u16;\n    for (i, &c) in s.iter().enumerate() {{\n        let d = match c {{\n            b'0'..=b'9' => c - b'0',\n"
                      "            b'a'..=b'f' => c - b'a' + 10,\n            _ => return Err(i as u8),\n        };\n"
                      "        v = v.checked_mul(16).and_then(|v| v.checked_add(d as u16)).ok_or(0xffu8)?;\n    }\n    Ok(v)\n}\n")
            self.fns.append(Fn(f, [(('slice', 'u8'), 'ref')], ('res', 'u16', 'u8')))

    # -- output

    def emit(self, t, x):
        if t == 'bool':
            return [f'put({par(x)} as u8);']
        if is_int(t):
            if width(t) == 8:
                return [f'put({x if t == "u8" else par(x) + " as u8"});']
            if width(t) == 16:
                return [f'put16({x if t == "u16" else par(x) + " as u16"});']
            return [f'for b in {par(x)}.to_le_bytes() {{', '    put(b);', '}']
        k, v = t[0], self.fresh('o')
        if k == 'opt':
            return [f'match {x} {{', f'    Some({v}) => {{', *indent(indent(self.emit(t[1], v))), '    }', '    None => put(0xa5),', '}']
        if k == 'res':
            return [f'match {x} {{', f'    Ok({v}) => {{', *indent(indent(self.emit(t[1], v))), '    }',
                    f'    Err({v}) => {{', *indent(indent(self.emit(t[2], v))), '    }', '}']
        if k == 'arr':
            return [f'for {v} in {x} {{', *indent(self.emit(t[1], v)), '}']
        if k == 'tup':
            return [l for i, e in enumerate(t[1:]) for l in self.emit(e, f'{x}.{i}')]
        if k == 'st':
            return [l for f, e in self.structs[t[1]] for l in self.emit(e, f'{x}.{f}')]
        lines = [f'match {x} {{']
        for i, (n, kind, fields) in enumerate(self.enums[t[1]]):
            names = [self.fresh('o') for _ in fields]
            pat = {'unit': '', 'tuple': f'({", ".join(names)})',
                   'struct': f' {{ {", ".join(f"{f}: {o}" for (f, _), o in zip(fields, names))} }}'}[kind]
            out = [f'put({i});'] + [l for (_, e), o in zip(fields, names) for l in self.emit(e, o)]
            lines += [f'    {t[1]}::{n}{pat} => {{', *indent(indent(out)), '    }']
        return lines + ['}']

    def test(self, budget, last):
        """The body of a function that computes and writes at most `budget` bytes, and the bytes. The last one calls
        every function that nobody called."""
        def write():
            lines, left = self.let(self.ity(32), 1, True), budget
            results = self.scope[-1:]
            for _ in range(self.pick((1, 3), (2, 4), (3, 3), (5, 2), (8, 1))):
                lines += self.stmt(2)
            for f in [f for f in self.fns if not f.called and (last or self.p(.5))]:
                before = len(self.scope)
                lines += self.call_with_places(f)
                results += self.scope[before:]
            own = [v for v in self.scope[len(self.globals):] if v.ty[0] != 'slice' and v not in results]
            for v in results + self.r.sample(own, len(own))[:5]:
                if self.size(v.ty) <= left:
                    left -= self.size(v.ty)
                    lines += self.emit(v.ty, v.base)
            return lines, budget - left
        lines, n = self.within(list(self.globals), write)
        return indent(lines), n

    def build(self):
        self.globals = []
        for make, chances in ((self.make_struct, (.5, .3)), (self.make_enum, (.45, .2)), (self.make_table, (.35, .15)),
                              (self.make_state, (.25,)), (self.make_idiom, (.4, .15)), (self.make_fn, (.7, .4, .2)),
                              (self.make_recursive, (.12,))):
            for c in chances:
                if self.p(c):
                    make()
        if self.structs:
            for make, c in ((self.make_methods, .5), (self.make_trait, .3)):
                if self.p(c):
                    make()
        tests, left = [], OUTPUT
        n = self.pick((1, 5), (2, 3), (3, 1))
        for i in range(n):
            body, used = self.test(left // (n - i), i == n - 1)
            left -= used
            t = self.fresh('t')
            tests.append(t)
            self.item(f'#[inline(never)]\nfn {t}() {{\n' + '\n'.join(body) + '\n}\n')
        calls = ''.join(f'    {t}();\n' for t in tests)
        head = ''.join(h + '\n' for h in self.head if h)
        return f'#![no_std]\n#![no_main]\nuse io::*;\n{head}\n' + '\n'.join(self.items) + \
            f'\n#[unsafe(no_mangle)]\npub extern "C" fn run_tests() {{\n{calls}}}\n'


if __name__ == '__main__':
    print(Program(int(sys.argv[1])).src, end='')
