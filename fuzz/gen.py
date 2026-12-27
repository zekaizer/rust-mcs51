#!/usr/bin/env python3
"""Random UB-free integer C program + its expected output.

    gen.py SEED          -> C source on stdout
    gen.py SEED --expect -> expected OUT bytes (hex) for the two input vectors in main.c

Every operation carries explicit casts, so the program can be evaluated here
with the target's rules (int = 16 bits, long = 32 bits) as an independent oracle.
"""
import random, sys

TYPES = ['uint8_t', 'int8_t', 'uint16_t', 'int16_t', 'uint32_t', 'int32_t']
W = {'uint8_t': 8, 'int8_t': 8, 'uint16_t': 16, 'int16_t': 16, 'uint32_t': 32, 'int32_t': 32}

VA = [0xF0,0x05,0x34,0x92,0xA7,0x3B,0x78,0x56,0x34,0x12,0x07,0x00,0x1D,0x0B,0x05,0x02]
VB = [0x7F,0x80,0xFF,0xFF,0x00,0x80,0x01,0x00,0x00,0x80,0xFD,0xFF,0x21,0x03,0xFA,0x09]


def conv(t, v):
    w = W[t]
    v &= (1 << w) - 1
    if t.startswith('int') and v >> (w - 1):
        v -= 1 << w
    return v


def cdiv(a, b):  # C truncating division
    q = abs(a) // abs(b)
    return q if (a >= 0) == (b >= 0) else -q


class N:  # expression node: (C text, evaluator)
    def __init__(s, c, ev):
        s.c, s.ev = c, ev


class Prog:
    def __init__(s, seed):
        s.r = random.Random(seed)
        s.vars = []
        s.arr = s.st = False
        s.depth_ok = True
        s.gt = s.r.choice(TYPES)
        s.ga0 = [conv(s.gt, s.r.randrange(1 << 32)) for _ in range(8)]
        s.ktt = s.r.choice(TYPES)
        s.kt = [conv(s.ktt, s.r.randrange(1 << 32)) for _ in range(8)]

    def leaf(s, t):
        r = s.r.random()
        if s.depth_ok and r < 0.25:
            k = s.r.choice(['ga', 'kt', 'hf', 'at'] + (['la'] if s.arr else []) + (['st'] if s.st else []))
            s.depth_ok = False   # keep memory reads from nesting deeply
            i = s.expr('uint8_t', 1)
            s.depth_ok = True
            if k == 'at':
                high = s.r.choice(['0x7D', 'page'])
                return N(f'({t})AT({high}, (uint8_t)({i.c} & 15))',
                         lambda e: conv(t, e['in'][conv('uint8_t', i.ev(e)) & 15]))
            if k == 'la':
                return N(f'({t})la[(uint8_t){i.c} % 6]',
                         lambda e: conv(t, e['arr'][conv('uint8_t', i.ev(e)) % 6]))
            if k == 'ga':
                return N(f'({t})GA[(uint8_t){i.c} & 7]',
                         lambda e: conv(t, e['g'][conv('uint8_t', i.ev(e)) & 7]))
            if k == 'kt':
                return N(f'({t})KT[(uint8_t){i.c} & 7]',
                         lambda e: conv(t, s.kt[conv('uint8_t', i.ev(e)) & 7]))
            if k == 'st':
                f = s.r.choice('abc')
                return N(f'({t})st.{f}', lambda e: conv(t, e['st'][f]))
            x = s.expr('uint16_t', 1)
            return N(f'({t})HF[(uint8_t){i.c} & 1]((uint16_t){x.c})',
                     lambda e: conv(t, HFN[conv('uint8_t', i.ev(e)) & 1](conv('uint16_t', x.ev(e)))))
        r = s.r.random()
        if s.vars and r < 0.55:
            n, _ = s.r.choice(s.vars)
            return N(f'({t}){n}', lambda e, n=n: conv(t, e['v'][n]))
        if r < 0.8:
            src = s.r.choice(['in8', 'in16', 'in32'])
            i = s.r.randrange({'in8': 16, 'in16': 15, 'in32': 13}[src])
            nb = {'in8': 1, 'in16': 2, 'in32': 4}[src]
            return N(f'({t}){src}({i})',
                     lambda e, i=i, nb=nb: conv(t, int.from_bytes(bytes(e['in'][i:i + nb]), 'little')))
        v = s.r.choice([0, 1, 2, 3, 7, 0x7F, 0x80, 0xFF, 0x100, 0x7FFF, 0x8000, 0xFFFF,
                        0x12345678, 0x80000000, 0xFFFFFFFF, s.r.randrange(1 << 32)])
        return N(f'({t}){v}UL', lambda e, v=v: conv(t, v))

    def expr(s, t, d):
        if d <= 0 or s.r.random() < 0.2:
            return s.leaf(t)
        w = W[t]
        ut = 'uint32_t' if w == 32 else 'uint16_t'
        st = 'int32_t' if w == 32 else 'int16_t'
        sw = 32 if w == 32 else 16
        U = lambda v: conv(ut, v)
        S = lambda v: conv(st, v)
        A = lambda: s.expr(s.r.choice(TYPES), d - 1)
        k = s.r.randrange(13)
        if k <= 3:
            op = s.r.choice('+-*' if k <= 2 else '&|^')
            a, b = A(), A()
            f = {'+': lambda x, y: x + y, '-': lambda x, y: x - y, '*': lambda x, y: x * y,
                 '&': lambda x, y: x & y, '|': lambda x, y: x | y, '^': lambda x, y: x ^ y}[op]
            return N(f'({t})(({ut}){a.c} {op} ({ut}){b.c})',
                     lambda e: conv(t, U(f(U(a.ev(e)), U(b.ev(e))))))
        if k == 4:
            op = s.r.choice('/%')
            a, b = A(), A()
            def ev(e):
                x, y = U(a.ev(e)), U(b.ev(e)) | 1
                return conv(t, x // y if op == '/' else x % y)
            return N(f'({t})(({ut}){a.c} {op} (({ut}){b.c} | 1))', ev)
        if k == 5:
            op = s.r.choice('/%')
            a, b = A(), A()
            def ev(e):
                x, y = S(a.ev(e)), S((U(b.ev(e)) & 0x7F) | 1)
                q = cdiv(x, y)
                return conv(t, q if op == '/' else x - q * y)
            return N(f'({t})(({st}){a.c} {op} ({st})((({ut}){b.c} & 0x7F) | 1))', ev)
        if k in (6, 7, 8):
            a, b = A(), A()
            if k == 6:
                return N(f'({t})(({ut}){a.c} << ((uint8_t){b.c} & {sw - 1}))',
                         lambda e: conv(t, U(U(a.ev(e)) << (conv('uint8_t', b.ev(e)) & (sw - 1)))))
            if k == 7:
                return N(f'({t})(({ut}){a.c} >> ((uint8_t){b.c} & {sw - 1}))',
                         lambda e: conv(t, U(a.ev(e)) >> (conv('uint8_t', b.ev(e)) & (sw - 1))))
            return N(f'({t})(({st}){a.c} >> ((uint8_t){b.c} & {sw - 1}))',
                     lambda e: conv(t, S(a.ev(e)) >> (conv('uint8_t', b.ev(e)) & (sw - 1))))
        if k == 9:
            ct = s.r.choice(TYPES)
            op = s.r.choice(['<', '<=', '>', '>=', '==', '!='])
            a, b = s.expr(ct, d - 1), s.expr(ct, d - 1)
            f = {'<': lambda x, y: x < y, '<=': lambda x, y: x <= y, '>': lambda x, y: x > y,
                 '>=': lambda x, y: x >= y, '==': lambda x, y: x == y, '!=': lambda x, y: x != y}[op]
            return N(f'({t})({a.c} {op} {b.c})', lambda e: conv(t, int(f(a.ev(e), b.ev(e)))))
        if k == 10:
            c, x, y = s.expr(t, d - 1), s.expr(t, d - 1), s.expr(t, d - 1)
            return N(f'({t})({c.c} ? {x.c} : {y.c})',
                     lambda e: conv(t, x.ev(e) if c.ev(e) else y.ev(e)))
        if k == 11:
            op = s.r.choice(['~', '!'])
            a = A()
            if op == '~':
                return N(f'({t})(~({ut}){a.c})', lambda e: conv(t, U(~U(a.ev(e)))))
            return N(f'({t})(!({ut}){a.c})', lambda e: conv(t, int(U(a.ev(e)) == 0)))
        a, b, c = s.expr('uint8_t', d - 1), s.expr('uint16_t', d - 1), s.expr('uint8_t', d - 1)
        return N(f'({t})(({a.c} && {b.c}) || {c.c})',
                 lambda e: conv(t, int(bool(a.ev(e) and b.ev(e)) or bool(c.ev(e)))))

    def params(s):
        """The parameters of a function; in some functions more than registers hold. Those have parameters of which `address`
        makes the two bytes of an address."""
        if s.r.random() < 0.7:
            return [(f'p{i}', s.r.choice(TYPES)) for i in range(s.r.randint(0, 3))], []
        params = [(f'p{i}', s.r.choice(TYPES) if s.r.random() < 0.15 else 'uint8_t') for i in range(s.r.randint(7, 11))]
        halves = []
        for half in 'high', 'low':
            halves += s.r.choice([[], [half], [f'{half}_x', f'{half}_y'], [f'{half}_if', f'{half}_else']])
        order = params + [(n, 'uint8_t') for n in halves]
        s.r.shuffle(order)
        return order, halves

    def address(s, halves):
        """A read of IN. Nothing else reads the parameters `halves`, so their loads can become a part of the address."""
        def half(name, other):
            if name in halves:
                return N(name, lambda e: e['v'][name])
            if f'{name}_x' in halves:
                return N(f'(uint8_t)({name}_x ^ {name}_y)', lambda e: e['v'][f'{name}_x'] ^ e['v'][f'{name}_y'])
            if f'{name}_if' in halves:
                c = s.expr('uint8_t', 1)
                return N(f'({c.c} & 1 ? {name}_if : {name}_else)',
                         lambda e: e['v'][f'{name}_if' if conv('uint8_t', c.ev(e)) & 1 else f'{name}_else'])
            return other
        x = s.expr('uint8_t', 1)
        high = half('high', N(s.r.choice(['0x7D', 'page']), lambda e: 0x7D))
        low = half('low', N(f'(uint8_t)({x.c} & 15)', lambda e: conv('uint8_t', x.ev(e)) & 15))
        return N(f'AT({high.c}, {low.c})', lambda e: e['in'][(high.ev(e) << 8 | low.ev(e)) - 0x7D00])

    def arguments(s, params):
        """The arguments of a call. Those for `address` make an address of IN."""
        args = {n: s.expr(t, 2 if len(params) < 4 else 1) for n, t in params}
        def value(name):
            if name == 'high':
                return N('page', lambda e: 0x7D)
            x = s.expr('uint8_t', 1)
            return N(f'(uint8_t)({x.c} & 15)', lambda e: conv('uint8_t', x.ev(e)) & 15)
        for name in 'high', 'low':
            for n in name, f'{name}_if', f'{name}_else':
                if n in args:
                    args[n] = value(name)
            if f'{name}_x' in args:
                x, v = args[f'{name}_x'], value(name)
                args[f'{name}_y'] = N(f'(uint8_t)({x.c} ^ {v.c})', lambda e, x=x, v=v: conv('uint8_t', x.ev(e) ^ v.ev(e)))
        return list(args.values())

    def build(s):
        s.funs, text = [], []
        for f in range(s.r.randint(1, 3)):
            rt = s.r.choice(TYPES)
            params, halves = s.params()
            s.vars = [p for p in params if p[0] not in halves]
            s.arr = s.st = False
            lines, steps = [], []
            if s.r.random() < 0.5:   # local array filled in a loop, then a pointer write
                at = s.r.choice(TYPES)
                s.vars.append(('j', 'uint8_t'))
                x = s.expr(at, 2)
                s.vars.remove(('j', 'uint8_t'))
                lines.append(f'    {at} la[6];')
                lines.append(f'    for (uint8_t j = 0; j < 6; j++)\n        la[j] = {x.c};')
                steps.append(('afill', at, x))
                s.arr = True
                k = s.r.randrange(5)
                i, y = s.expr('uint8_t', 1), s.expr(at, 2)
                lines.append(f'    {{ {at} *pp = &la[{k}]; pp[(uint8_t){i.c} & 1] = {y.c}; }}')
                steps.append(('aset', at, k, i, y))
            if s.r.random() < 0.4:   # struct with mixed field widths
                xs = {f: s.expr(ft, 2) for f, ft in (('a', 'uint8_t'), ('b', 'int16_t'), ('c', 'uint32_t'))}
                lines.append('    struct { uint8_t a; int16_t b; uint32_t c; } st;')
                for fld in 'abc':
                    lines.append(f'    st.{fld} = {xs[fld].c};')
                steps.append(('sset', xs))
                s.st = True
            if s.r.random() < 0.5:   # write to mutable global array
                i, y = s.expr('uint8_t', 1), s.expr(s.gt, 2)
                lines.append(f'    GA[(uint8_t){i.c} & 7] = {y.c};')
                steps.append(('gset', i, y))
            if halves:
                x = s.address(halves)
                lines.append(f'    uint8_t at = {x.c};')
                steps.append(('set', 'at', 'uint8_t', x))
                s.vars.append(('at', 'uint8_t'))
            for v in range(s.r.randint(1, 4)):
                vt = s.r.choice(TYPES)
                x = s.expr(vt, 3)
                lines.append(f'    {vt} v{v} = {x.c};')
                steps.append(('set', f'v{v}', vt, x))
                s.vars.append((f'v{v}', vt))
            if s.r.random() < 0.6:
                at = s.r.choice(TYPES)
                init = s.expr(at, 1)
                lines.append(f'    {at} acc = {init.c};')
                steps.append(('set', 'acc', at, init))
                s.vars.append(('acc', at))
                k = s.r.randrange(16)
                s.vars.append(('i', 'uint8_t'))
                body = s.expr(at, 2)
                lines.append(f'    for (uint8_t i = 0; i < (in8({k}) & 7); i++) {{')
                lines.append(f'        acc = {body.c};')
                if s.r.random() < 0.3:
                    lines.append(f'        if ({s.expr("uint8_t", 1).c} & 1) continue;')
                lines.append('    }')
                s.vars.remove(('i', 'uint8_t'))
                steps.append(('loop', k, at, body))
            ret = s.expr(rt, 3)
            lines.append(f'    return {ret.c};')
            ps = ', '.join(f'{t} {n}' for n, t in params) or 'void'
            text.append(f'NOINLINE static {rt} f{f}({ps})\n{{\n' + '\n'.join(lines) + '\n}\n')
            s.funs.append((f'f{f}', rt, params, steps, ret))
        s.vars = []
        s.arr = s.st = False
        s.calls = []
        for name, rt, params, steps, ret in s.funs:
            for _ in range(2):
                s.calls.append((name, s.arguments(params)))
        calls = [f'    put32((uint32_t){n}({", ".join(a.c for a in args)}));' for n, args in s.calls]
        glob = (f'static {s.gt} GA[8] = {{{", ".join(f"({s.gt})0x{v & 0xFFFFFFFF:X}UL" for v in s.ga0)}}};\n'
                f'static const {s.ktt} KT[8] = {{{", ".join(f"({s.ktt})0x{v & 0xFFFFFFFF:X}UL" for v in s.kt)}}};\n')
        return PRELUDE + glob + '\n'.join(text) + '\nvoid run_tests(void)\n{\n' + '\n'.join(calls) + '\n}\n'

    def expect(s):
        out = []
        funs = {f[0]: f for f in s.funs}
        g = list(s.ga0)
        for vec in (VA, VB):
            for name, args in s.calls:
                _, rt, params, steps, ret = funs[name]
                e = {'in': vec, 'v': {}, 'g': g, 'arr': None, 'st': None}
                argv = [conv(t, a.ev({'in': vec, 'v': {}, 'g': g})) for (_, t), a in zip(params, args)]
                for (pn, _), av in zip(params, argv):
                    e['v'][pn] = av
                for st in steps:
                    if st[0] == 'afill':
                        _, at, x = st
                        e['arr'] = [0] * 6
                        for j in range(6):
                            e['v']['j'] = j
                            e['arr'][j] = conv(at, x.ev(e))
                        continue
                    if st[0] == 'aset':
                        _, at, k, i, y = st
                        e['arr'][k + (conv('uint8_t', i.ev(e)) & 1)] = conv(at, y.ev(e))
                        continue
                    if st[0] == 'sset':
                        e['st'] = {f: conv(ft, st[1][f].ev(e))
                                   for f, ft in (('a', 'uint8_t'), ('b', 'int16_t'), ('c', 'uint32_t'))}
                        continue
                    if st[0] == 'gset':
                        _, i, y = st
                        idx = conv('uint8_t', i.ev(e)) & 7
                        g[idx] = conv(s.gt, y.ev(e))
                        continue
                    if st[0] == 'set':
                        _, n, t, x = st
                        e['v'][n] = conv(t, x.ev(e))
                    else:
                        _, k, at, body = st
                        for i in range(vec[k] & 7):
                            e['v']['i'] = i
                            e['v']['acc'] = conv(at, body.ev(e))
                out += list(conv('uint32_t', ret.ev(e)).to_bytes(4, 'little'))
        return out


HFN = [lambda x: ((x * 3) & 0xFFFF) ^ 0x55, lambda x: (x + 7) & 0xFFFF]

PRELUDE = r'''#include <stdint.h>
#ifdef __SDCC
#define XMEM __xdata
#define NOINLINE
#else
#define XMEM
#define NOINLINE __attribute__((noinline))
#endif
#define IN ((volatile XMEM uint8_t *)0x7D00)
#define OUT ((volatile XMEM uint8_t *)0x7C00)
/* The compiler does not know the high byte of the address of IN if it is read from `page`. */
#define AT(high, low) (*(volatile XMEM uint8_t *)((uint16_t)(high) << 8 | (low)))
static volatile uint8_t page = 0x7D;
static uint8_t pos;
static void put8(uint8_t v) { OUT[pos++] = v; }
static void put16(uint16_t v) { put8(v); put8(v >> 8); }
static void put32(uint32_t v) { put16(v); put16(v >> 16); }
static uint8_t in8(uint8_t i) { return IN[i]; }
static uint16_t in16(uint8_t i) { return IN[i] | ((uint16_t)IN[i + 1] << 8); }
static uint32_t in32(uint8_t i) { return in16(i) | ((uint32_t)in16(i + 2) << 16); }
NOINLINE static uint16_t h0(uint16_t x) { return (uint16_t)(x * 3u) ^ 0x55; }
NOINLINE static uint16_t h1(uint16_t x) { return (uint16_t)(x + 7u); }
static uint16_t (*const HF[2])(uint16_t) = {h0, h1};
'''

if __name__ == '__main__':
    p = Prog(int(sys.argv[1]))
    src = p.build()
    if len(sys.argv) > 2 and sys.argv[2] == '--expect':
        print(' '.join('%02x' % b for b in p.expect()))
    else:
        print(src)
