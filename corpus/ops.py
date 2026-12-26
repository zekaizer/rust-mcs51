#!/usr/bin/env python3
"""Checks single operations of LLVM IR on integers and f32: compiles them, runs them in ucsim, compares with Python.

usage: ops.py [-j N] [-O LEVELS] [-s SEEDS] [-b FIRST_SEED] [-m MODES] [-r FIRST:COUNT] [-k WORK_DIR] [REGEX]
                                                                 random operands
       ops.py --write                                            writes corpus/cases/ops/*.ll anew

REGEX selects by name, such as `sdiv.32` or `fadd`. The modes: v, all operands are loaded; c, the last one is a
constant; l, the first one is; f, the operation is in a function that gets its operands by value. A failure names the
operands. The cases that --write makes contain the same operations with fixed operands and one checksum for each.
Tools and -r as for run.py: with 8 virtual registers the stored cases with 128-bit integers are refused as a whole, and
here only the operations that need more.
"""
import argparse, concurrent.futures, dataclasses, math, pathlib, random, re, tempfile, typing
from fractions import Fraction
import run


def U(v, w):
    return v & ((1 << w) - 1)


def S(v, w):
    return U(v, w) - (U(v, w) >> (w - 1) << w)


@dataclasses.dataclass
class Op:
    ir: str                       # computes %r from %a, %b, %c; N is the width, M twice the width
    f: typing.Callable            # the same in Python: operands without sign, then the width
    args: int = 2
    ret: typing.Any = None        # width of the result, None for N, 'M', or 'f' for f32
    ok: typing.Callable = None    # whether the operation is defined for these operands
    of: str = 'N'                 # 'f' when the operands are f32
    group: str = ''


OPS = {}                          # (name, width) -> Op
W5 = (8, 16, 32, 64, 128)
W6 = (1, *W5)
GROUP = ''


def op(name, ir, f, widths=W5, **k):
    for w in widths:
        OPS[name, w] = Op(ir, f, group=GROUP, **k)


def call(name, n=2):
    return f'%r = call iN @llvm.{name}.iN(' + ', '.join(f'iN %{c}' for c in 'abc'[:n]) + ')'


def quotient(a, b):
    return -(abs(a) // abs(b)) if (a < 0) != (b < 0) else abs(a) // abs(b)


def remainder(a, b):
    return a - b * quotient(a, b)


def clamp(v, w, signed):
    return max(-(1 << w - 1), min((1 << w - 1) - 1, v)) if signed else max(0, min((1 << w) - 1, v))


def fits(v, w, signed):
    return v == clamp(v, w, signed)


# --- integers ---------------------------------------------------------------------------------------------------------
GROUP = 'add'
op('add', '%r = add iN %a, %b', lambda a, b, w: a + b, W6)
op('sub', '%r = sub iN %a, %b', lambda a, b, w: a - b, W6)
op('and', '%r = and iN %a, %b', lambda a, b, w: a & b, W6)
op('or', '%r = or iN %a, %b', lambda a, b, w: a | b, W6)
op('xor', '%r = xor iN %a, %b', lambda a, b, w: a ^ b, W6)
op('neg', '%r = sub iN 0, %a', lambda a, w: -a, W6, args=1)
op('not', '%r = xor iN %a, -1', lambda a, w: ~a, W6, args=1)
SUMS = dict(uadd=lambda a, b, w: U(a, w) + U(b, w), usub=lambda a, b, w: U(a, w) - U(b, w),
            sadd=lambda a, b, w: S(a, w) + S(b, w), ssub=lambda a, b, w: S(a, w) - S(b, w))
PRODUCTS = dict(umul=lambda a, b, w: U(a, w) * U(b, w), smul=lambda a, b, w: S(a, w) * S(b, w))
for n, g in SUMS.items():
    op(n + '.sat', call(n + '.sat'), lambda a, b, w, g=g, s=n[0] == 's': clamp(g(a, b, w), w, s), W6)
for n, g in {**SUMS, **PRODUCTS}.items():
    GROUP = 'add' if n in SUMS else 'mul'
    pair = f'%p = call {{iN, i1}} @llvm.{n}.with.overflow.iN(iN %a, iN %b)\n'
    bit = '%o = extractvalue {iN, i1} %p, 1\n'
    op(n + '.over', pair + bit + '%r = zext i1 %o to i8', lambda a, b, w, g=g, s=n[0] == 's': not fits(g(a, b, w), w, s),
       W6, ret=8)
    op(n + '.checked', pair + bit + '%v = extractvalue {iN, i1} %p, 0\n%r = select i1 %o, iN 1, iN %v',
       lambda a, b, w, g=g, s=n[0] == 's': g(a, b, w) if fits(g(a, b, w), w, s) else 1, W6)

GROUP = 'mul'
op('mul', '%r = mul iN %a, %b', lambda a, b, w: a * b, W6)
for u, x in ('u', 'zext'), ('s', 'sext'):
    both = f'%x = {x} iN %a to iM\n%y = {x} iN %b to iM\n'
    op(u + 'mul.wide', both + '%r = mul iM %x, %y', PRODUCTS[u + 'mul'], (8, 16, 32, 64), ret='M')
    op(u + 'mul.high', both + '%m = mul iM %x, %y\n%h = lshr iM %m, WIDTH\n%r = trunc iM %h to iN',
       lambda a, b, w, g=PRODUCTS[u + 'mul']: g(a, b, w) >> w, (8, 16, 32, 64))

GROUP = 'div'
UDEF = lambda a, b, w: U(b, w) != 0
SDEF = lambda a, b, w: U(b, w) != 0 and (S(a, w), S(b, w)) != (-(1 << w - 1), -1)
op('udiv', '%r = udiv iN %a, %b', lambda a, b, w: U(a, w) // U(b, w), W6, ok=UDEF)
op('urem', '%r = urem iN %a, %b', lambda a, b, w: U(a, w) % U(b, w), W6, ok=UDEF)
op('sdiv', '%r = sdiv iN %a, %b', lambda a, b, w: quotient(S(a, w), S(b, w)), ok=SDEF)
op('srem', '%r = srem iN %a, %b', lambda a, b, w: remainder(S(a, w), S(b, w)), ok=SDEF)
op('udivrem', '%q = udiv iN %a, %b\n%m = urem iN %a, %b\n%r = xor iN %q, %m',
   lambda a, b, w: U(a, w) // U(b, w) ^ U(a, w) % U(b, w), ok=UDEF)
op('sdivrem', '%q = sdiv iN %a, %b\n%m = srem iN %a, %b\n%r = xor iN %q, %m',
   lambda a, b, w: quotient(S(a, w), S(b, w)) ^ remainder(S(a, w), S(b, w)), ok=SDEF)

GROUP = 'shift'
LESS = lambda a, b, w: U(b, w) < w
for n, g in dict(shl=lambda a, b, w: a << b, lshr=lambda a, b, w: U(a, w) >> b, ashr=lambda a, b, w: S(a, w) >> b).items():
    op(n, f'%r = {n} iN %a, %b', g, ok=LESS)
    op(n + '.masked', f'%m = and iN %b, MASK\n%r = {n} iN %a, %m', lambda a, b, w, g=g: g(a, b & (w - 1), w))
op('ushl.sat', call('ushl.sat'), lambda a, b, w: clamp(a << b, w, False), ok=LESS)
op('sshl.sat', call('sshl.sat'), lambda a, b, w: clamp(S(a, w) << b, w, True), ok=LESS)

GROUP = 'rotate'
op('fshl', call('fshl', 3), lambda a, b, c, w: (a << w | b) << c % w >> w, args=3)
op('fshr', call('fshr', 3), lambda a, b, c, w: (a << w | b) >> c % w, args=3)
op('rotl', '%r = call iN @llvm.fshl.iN(iN %a, iN %a, iN %b)', lambda a, b, w: (a << w | a) << b % w >> w)
op('rotr', '%r = call iN @llvm.fshr.iN(iN %a, iN %a, iN %b)', lambda a, b, w: (a << w | a) >> b % w)
op('bswap', call('bswap', 1), lambda a, w: int.from_bytes(a.to_bytes(w // 8, 'little'), 'big'), W5[1:], args=1)
op('bitreverse', call('bitreverse', 1), lambda a, w: int(f'{a:0{w}b}'[::-1], 2), args=1)

GROUP = 'bits'
op('ctpop', call('ctpop', 1), lambda a, w: a.bit_count(), W6, args=1)
op('ctlz', '%r = call iN @llvm.ctlz.iN(iN %a, i1 false)', lambda a, w: w - a.bit_length(), W6, args=1)
op('cttz', '%r = call iN @llvm.cttz.iN(iN %a, i1 false)', lambda a, w: (a & -a).bit_length() - 1 if a else w, W6, args=1)
op('ctlz.nonzero', '%r = call iN @llvm.ctlz.iN(iN %a, i1 true)', lambda a, w: w - a.bit_length(), args=1,
   ok=lambda a, w: a != 0)
op('cttz.nonzero', '%r = call iN @llvm.cttz.iN(iN %a, i1 true)', lambda a, w: (a & -a).bit_length() - 1, args=1,
   ok=lambda a, w: a != 0)
op('abs', '%r = call iN @llvm.abs.iN(iN %a, i1 false)', lambda a, w: abs(S(a, w)), args=1)
for n, pick, view in (('smax', max, S), ('smin', min, S), ('umax', max, U), ('umin', min, U)):
    op(n, call(n), lambda a, b, w, p=pick, v=view: p(v(a, w), v(b, w)), W6)

PREDICATES = {'eq': lambda x, y: x == y, 'ne': lambda x, y: x != y, 'lt': lambda x, y: x < y, 'le': lambda x, y: x <= y,
              'gt': lambda x, y: x > y, 'ge': lambda x, y: x >= y}
for p, sign in [('eq', U), ('ne', U), *((s + p, v) for s, v in (('u', U), ('s', S)) for p in ('lt', 'le', 'gt', 'ge'))]:
    g = lambda a, b, w, t=PREDICATES[p[-2:]], v=sign: t(v(a, w), v(b, w))
    cond = f'%c1 = icmp {p} iN %a, %b\n'
    GROUP = 'compare'
    op('icmp.' + p, cond + '%r = zext i1 %c1 to i8', g, W6, ret=8)
    op('mask.' + p, cond + '%r = sext i1 %c1 to i16', lambda a, b, w, g=g: -g(a, b, w), W6, ret=16)
    GROUP = 'select'
    op('select.' + p, cond + '%r = select i1 %c1, iN %c, iN %b', lambda a, b, c, w, g=g: c if g(a, b, w) else b, W6, args=3)
    op('branch.' + p, cond + 'br i1 %c1, label %t, label %f\nt:\nstore volatile i8 7, ptr addrspace(4) @side\nbr label %j\n'
       'f:\nbr label %j\nj:\n%r = phi iN [%a, %t], [%b, %f]', lambda a, b, w, g=g: a if g(a, b, w) else b, W6)
GROUP = 'compare'
op('ucmp', '%r = call i8 @llvm.ucmp.i8.iN(iN %a, iN %b)', lambda a, b, w: (a > b) - (a < b), W6, ret=8)
op('scmp', '%r = call i8 @llvm.scmp.i8.iN(iN %a, iN %b)', lambda a, b, w: (S(a, w) > S(b, w)) - (S(a, w) < S(b, w)), W6,
   ret=8)

GROUP = 'convert'
for m in W5:
    op(f'zext{m}', f'%r = zext iN %a to i{m}', lambda a, w: a, [w for w in W6 if w < m], args=1, ret=m)
    op(f'sext{m}', f'%r = sext iN %a to i{m}', lambda a, w: S(a, w), [w for w in W6 if w < m], args=1, ret=m)
for m in W6:
    op(f'trunc{m}', f'%t = trunc iN %a to i{m}\n%r = ' + (f'zext i1 %t to i8' if m == 1 else f'freeze i{m} %t'),
       lambda a, w, m=m: U(a, m), [w for w in W5 if w > m], args=1, ret=max(m, 8))
for m in (1, 3, 4, 7, 8, 12, 16, 24, 32, 33, 48, 64):
    for x, view in ('zext', U), ('sext', S):
        op(f'{x}.in{m}', f'%t = trunc iN %a to i{m}\n%r = {x} i{m} %t to iN', lambda a, w, m=m, v=view: v(a, m),
           [w for w in W5 if w > m], args=1)

GROUP = 'switch'
SPARSE, DENSE = [0, 1, 5, 100, -1, -128], list(range(12))
for n, values in ('sparse', SPARSE), ('dense', DENSE):
    op('switch.' + n, 'switch iN %a, label %d [' + ' '.join(f'iN {v}, label %x{k}' for k, v in enumerate(values)) + ']\n'
       + ''.join(f'x{k}:\nbr label %d\n' for k in range(len(values))) + 'd:\n%r = phi i8 [99, %e], '
       + ', '.join(f'[{k * 7 % 23}, %x{k}]' for k in range(len(values))),
       lambda a, w, v=values: v.index(S(a, w)) * 7 % 23 if S(a, w) in v else 99, args=1, ret=8)

# --- f32: values are bits; every NaN counts as the same ---------------------------------------------------------------
NAN, INF, SIGN = 0x7FC00000, 0x7F800000, 1 << 31
WF = ('f32',)


def is_nan(a):
    return a & ~SIGN > INF


def is_inf(a):
    return a & ~SIGN == INF


def is_zero(a):
    return a & ~SIGN == 0


def value(a):
    """The exact value; an infinity is larger than all numbers."""
    if is_inf(a):
        v = Fraction(2) ** 200
    else:
        e, m = a >> 23 & 255, a & 0x7FFFFF
        v = (m | (e > 0) << 23) * Fraction(2) ** (max(e, 1) - 150)
    return -v if a & SIGN else v


def nearest(v, negative_zero=False):
    """The f32 nearest to a Fraction, ties to even."""
    if v == 0:
        return SIGN if negative_zero else 0
    sign, v = SIGN if v < 0 else 0, abs(v)
    e = v.numerator.bit_length() - v.denominator.bit_length()
    e = max(e - (Fraction(2) ** e > v), -126)
    n = round(v / Fraction(2) ** (e - 23))
    return sign | min((e + 126 << 23) + n, INF)


def fadd(a, b, _=0):
    if is_nan(a) or is_nan(b) or is_inf(a) and is_inf(b) and a != b:
        return NAN
    if is_inf(a) or is_inf(b):
        return a if is_inf(a) else b
    return a & b if is_zero(a) and is_zero(b) else nearest(value(a) + value(b))


def fmul(a, b, _=0):
    sign = (a ^ b) & SIGN
    if is_nan(a) or is_nan(b) or is_inf(a) and is_zero(b) or is_inf(b) and is_zero(a):
        return NAN
    return sign | INF if is_inf(a) or is_inf(b) else nearest(value(a) * value(b), sign)


def fdiv(a, b, _=0):
    sign = (a ^ b) & SIGN
    if is_nan(a) or is_nan(b) or is_inf(a) and is_inf(b) or is_zero(a) and is_zero(b):
        return NAN
    if is_inf(a) or is_zero(b):
        return sign | INF
    return sign if is_inf(b) else nearest(value(a) / value(b), sign)


def frem(a, b, _=0):
    if is_nan(a) or is_nan(b) or is_inf(a) or is_zero(b):
        return NAN
    r = abs(value(a)) % abs(value(b)) if not is_inf(b) else abs(value(a))
    return nearest(-r if a & SIGN else r, a & SIGN)


def fma(a, b, c, _=0):
    if is_inf(a) or is_inf(b) or is_nan(fmul(a, b)):
        return fadd(fmul(a, b), c)
    if is_nan(c) or is_inf(c):
        return c
    v = value(a) * value(b) + value(c)
    return nearest(v, (a ^ b) & c & SIGN)


def fsqrt(a, _=0):
    if is_nan(a) or is_zero(a) or a == INF:
        return a
    if a & SIGN:
        return NAN
    n = int(value(a) * 2 ** 200)
    root = math.isqrt(n)
    return nearest(Fraction(2 * root + (root * root != n), 2) / 2 ** 100)


def rounded(a, how):
    if is_nan(a) or is_inf(a):
        return a
    whole, rest = divmod(abs(value(a)), 1)
    negative = a & SIGN
    whole += {'trunc': False, 'floor': negative and rest > 0, 'ceil': not negative and rest > 0,
              'round': rest >= Fraction(1, 2)}.get(how, rest > Fraction(1, 2) or rest == Fraction(1, 2) and whole % 2)
    return nearest(Fraction(-whole if negative else whole), negative)


def extreme(a, b, pick, nan_wins):
    if is_nan(a) or is_nan(b):
        return NAN if nan_wins or is_nan(a) and is_nan(b) else b if is_nan(a) else a
    return pick(a, b, key=lambda x: (value(x), not x & SIGN))


def integer(a, w, signed):
    return 0 if is_nan(a) else clamp(int(value(a)), w, signed)


GROUP = 'f32-arithmetic'
F = dict(widths=WF, of='f', ret='f')
op('fadd', '%r = fadd float %a, %b', fadd, **F)
op('fsub', '%r = fsub float %a, %b', lambda a, b, _: fadd(a, b ^ SIGN), **F)
op('fmul', '%r = fmul float %a, %b', fmul, **F)
op('fdiv', '%r = fdiv float %a, %b', fdiv, **F)
op('frem', '%r = frem float %a, %b', frem, **F)
op('fma', '%r = call float @llvm.fma.f32(float %a, float %b, float %c)', fma, args=3, **F)
op('fmuladd', '%r = call float @llvm.fmuladd.f32(float %a, float %b, float %c)',
   lambda a, b, c, _: fadd(fmul(a, b), c), args=3, **F)
op('sqrt', '%r = call float @llvm.sqrt.f32(float %a)', fsqrt, args=1, **F)
op('fneg', '%r = fneg float %a', lambda a, _: a ^ SIGN, args=1, **F)
op('fabs', '%r = call float @llvm.fabs.f32(float %a)', lambda a, _: a & ~SIGN, args=1, **F)
op('copysign', '%r = call float @llvm.copysign.f32(float %a, float %b)', lambda a, b, _: a & ~SIGN | b & SIGN, **F)

GROUP = 'f32-round'
for n in ('trunc', 'floor', 'ceil', 'round', 'roundeven', 'rint', 'nearbyint'):
    op(n, f'%r = call float @llvm.{n}.f32(float %a)', lambda a, _, n=n: rounded(a, n), args=1, **F)
for n, pick, nan in (('minnum', min, 0), ('maxnum', max, 0), ('minimumnum', min, 0), ('maximumnum', max, 0),
                     ('minimum', min, 1), ('maximum', max, 1)):
    op(n, f'%r = call float @llvm.{n}.f32(float %a, float %b)', lambda a, b, _, p=pick, nan=nan: extreme(a, b, p, nan), **F)

GROUP = 'f32-compare'
UNORDERED = lambda a, b: is_nan(a) or is_nan(b)
for p, t in PREDICATES.items():
    for u in 'ou':
        op(f'fcmp.{u}{p}', f'%c1 = fcmp {u}{p} float %a, %b\n%r = zext i1 %c1 to i8',
           lambda a, b, _, t=t, u=u: u == 'u' if UNORDERED(a, b) else t(value(a), value(b)), WF, of='f', ret=8)
op('fcmp.ord', '%c1 = fcmp ord float %a, %b\n%r = zext i1 %c1 to i8', lambda a, b, _: not UNORDERED(a, b), WF, of='f', ret=8)
op('fcmp.uno', '%c1 = fcmp uno float %a, %b\n%r = zext i1 %c1 to i8', lambda a, b, _: UNORDERED(a, b), WF, of='f', ret=8)
op('fselect', '%c1 = fcmp olt float %a, %b\n%r = select i1 %c1, float %a, float %b',
   lambda a, b, _: a if not UNORDERED(a, b) and value(a) < value(b) else b, **F)

GROUP = 'f32-convert'
for s in (True, False):
    i = 'si' if s else 'ui'
    op(f'fpto{i}', f'%r = fpto{i} float %a to iN', lambda a, w, s=s: integer(a, w, s), args=1, of='f',
       ok=lambda a, w, s=s: not is_nan(a) and fits(int(value(a)), w, s))
    op(f'fpto{i}.sat', f'%r = call iN @llvm.fpto{i}.sat.iN.f32(float %a)', lambda a, w, s=s: integer(a, w, s), args=1, of='f')
    op(f'{i}tofp', f'%r = {i}tofp iN %a to float', lambda a, w, s=s: nearest(Fraction(S(a, w) if s else a)), args=1, ret='f')


# --- operands ---------------------------------------------------------------------------------------------------------
F_SPECIAL = [0, 1, 2, 0x7FFFFF, 0x800000, 0x800001, 0xFFFFFF, INF, INF - 1, NAN, INF + 1, 0x3F800000, 0x3F800001, 0x3F7FFFFF,
             0x3F000000, 0x3EFFFFFF, 0x3F000001, 0x3FC00000, 0x40000000, 0x40200000, 0x4B000000, 0x4B000001, 0x4AFFFFFF,
             0x4B7FFFFF, 0x4B800000, 0x42FE0000, 0x43000000, 0x437F0000, 0x43800000, 0x46FFFE00, 0x47000000, 0x477FFF00,
             0x47800000, 0x4EFFFFFF, 0x4F000000, 0x4F7FFFFF, 0x4F800000, 0x5EFFFFFF, 0x5F000000, 0x5F7FFFFF, 0x5F800000]


def random_float(rng, near):
    kind = rng.random()
    if kind < .25:
        a = rng.choice(F_SPECIAL)
    elif kind < .5 and near is not None:
        a = near + rng.choice([0, 0, 1, -1, 0x800000, -0x800000, rng.randrange(-1 << 26, 1 << 26), rng.randrange(-4096, 4096)])
    elif kind < .8:
        a = rng.randrange(110, 170) << 23 | rng.getrandbits(23) >> rng.choice([0, 0, 18]) << rng.choice([0, 0, 18]) & 0x7FFFFF
    else:
        a = rng.getrandbits(rng.choice([rng.randint(1, 23), 31]))
    return U(a, 31) | rng.getrandbits(1) << 31


def random_int(rng, w):
    """Each half, half of the half and so on is likely to be a value at a border."""
    if w <= 8:
        return U(rng.choice([0, 0, 1, -1, -1, 127, 128, 2, 16, rng.getrandbits(8), rng.getrandbits(8)]), w)
    kind = rng.random()
    if kind < .3:
        return U(rng.choice([1, -1]) * rng.getrandbits(rng.randint(1, w)), w)
    low = random_int(rng, w // 2)
    high = rng.choice([0, -1, 1 << w // 2 - 1, random_int(rng, w // 2), random_int(rng, w // 2)])
    return U(high << w // 2 | low, w)


def operands(o, name, w, rng):
    v = []
    for _ in range(o.args):
        near = v[-1] if v and rng.random() < .3 else None
        if o.of == 'f':
            v.append(random_float(rng, near))
        else:
            v.append(U(near + rng.choice([0, 0, 1, -1, 256]), w) if near is not None else random_int(rng, w))
    if re.match(r'shl|[al]shr|.shl|rot|fsh', name) and rng.random() < .9:
        v[-1] = U(rng.randrange(w), w)
    return v


def bits(kind, w):
    return {None: w, 'N': w, 'M': 2 * w if w != 'f32' else 0, 'f': 32}.get(kind, kind)


def size(b):
    return (b + 7) // 8


def typed(kind, w):
    return 'float' if kind == 'f' else f'i{bits(kind, w)}'


def result(o, w, v):
    return U(int(o.f(*v, w)), bits(o.ret, w))


def body(o, w, const):
    """The operation with constants for some operands, and the names of the others."""
    ir = o.ir.replace('MASK', str(w - 1) if w != 'f32' else '').replace('WIDTH', str(w))
    for k, c in const.items():
        text = f'bitcast (i32 {c} to float)' if o.of == 'f' else str(S(c, w)) if w > 1 else ('false', 'true')[c]
        ir = re.sub(f'%{"abc"[k]}\\b', text, ir)
    ir = re.sub(r'\biN\b', f'i{w}', ir)
    return re.sub(r'\biM\b', f'i{2 * w}' if w != 'f32' else '', ir), [k for k in range(o.args) if k not in const]


X = 'ptr addrspace(4)'
HEAD = f'''target datalayout = "{run.DATALAYOUT}"
target triple = "mcs51"
@side = internal addrspace(4) global i8 0
'''


def function(name, o, w, const, stride, by_value):
    """void name(in, out) for operands that are `stride` bytes apart."""
    ir, loaded = body(o, w, const)
    t, r = typed(o.of, w), typed(o.ret, w)
    head = f'define internal void @{name}({X} %in, {X} %out) noinline {{\n' + loads(t, loaded, stride)
    out = f'store {r} %r, {X} %out, align 1\nret void\n}}\n'
    if not by_value:
        return f'{head}br label %e\ne:\n{ir}\n{out}'
    args = ', '.join(f'{t} %{"abc"[k]}' for k in loaded)
    return (f'define internal {r} @{name}.value({args}) noinline {{\nbr label %e\ne:\n{ir}\nret {r} %r\n}}\n'
            f'{head}%r = call {r} @{name}.value({args})\n{out}')


def loads(t, which, stride):
    return ''.join((f'%p{k} = getelementptr i8, {X} %in, i16 {k * stride}\n' if k else '')
                   + f'%{"abc"[k]} = load {t}, {X} {f"%p{k}" if k else "%in"}, align 1\n' for k in which)


def table(data):
    return f'@in = internal addrspace(4) global [{len(data)} x i8] c"' + ''.join(f'\\{x:02X}' for x in data) + '"\n'


# --- random operands --------------------------------------------------------------------------------------------------
def check(job):
    (name, w), mode, level, seed, base = job
    o = OPS[name, w]
    rng = random.Random(f'{name}{w}{mode}{seed}')
    if o.args < 2 and mode in 'cl':
        return None
    const = {'c': o.args - 1, 'l': 0}.get(mode)
    vectors, first = [], None
    out = size(bits(o.ret, w))
    for _ in range(20000):
        v = operands(o, name, w, rng)
        if const is not None:
            first = v[const] if first is None else first
            v[const] = first
        if o.ok and not o.ok(*v, w):
            first = first if vectors else None
            continue
        vectors.append(v)
        if len(vectors) == min(40, 240 // out):
            break
    step = size(bits(o.of, w))
    data = b''.join(x.to_bytes(step, 'little') for v in vectors for x in v)
    ir = HEAD + table(data) + function('op', o, w, {} if const is None else {const: first}, step, mode == 'f') + f'''
define void @run_tests() {{
  br label %l
l:
  %i = phi i16 [0, %0], [%j, %l]
  %x = mul i16 %i, {step * o.args}
  %y = mul i16 %i, {out}
  %p = getelementptr i8, {X} @in, i16 %x
  %q = getelementptr i8, {X} inttoptr (i16 31744 to {X}), i16 %y
  call void @op({X} %p, {X} %q)
  %j = add i16 %i, 1
  %c = icmp eq i16 %j, {len(vectors)}
  br i1 %c, label %d, label %l
d:
  ret void
}}
'''
    work = base / f'{name}.{w}.{mode}.{level}.{seed}'
    work.mkdir(parents=True, exist_ok=True)
    (work / 'op.ll').write_text(ir)
    try:
        run.build(work / 'op.ll', work, level)
    except run.BuildError as e:
        return run.TOO_FEW if run.TOO_FEW in str(e) else str(e)[:300]
    got = run.simulate(work)
    for i, v in enumerate(vectors):
        want, found = result(o, w, v), int.from_bytes(got.out[i * out:i * out + out], 'little')
        if want != found and not (o.ret == 'f' and is_nan(want) and is_nan(found)):
            return f'{got.problem or got.overflow} {", ".join(map(hex, v))} -> {found:#x}, not {want:#x}'
    return got.problem


# --- the cases of the corpus ------------------------------------------------------------------------------------------
ROWS, STRIDE = 16, 16
DRIVER = f"""
@hash = internal addrspace(4) global i16 0
@pos = internal addrspace(4) global i16 0

; Calls %f for the rows of the table that %rows has a bit for. Writes a checksum of the %n bytes that each call leaves
; in @tmp.
define internal void @each(ptr %f, i16 %n, i16 %rows) noinline {{
  store i16 0, {X} @hash
  br label %l
l:
  %i = phi i16 [0, %0], [%i2, %next]
  %left = phi i16 [%rows, %0], [%left2, %next]
  %bit = and i16 %left, 1
  %use = icmp ne i16 %bit, 0
  br i1 %use, label %go, label %next
go:
  %p = getelementptr i8, {X} @in, i16 %i
  call void %f({X} %p)
  br label %b
b:
  %k = phi i16 [0, %go], [%k2, %b]
  %q = getelementptr i8, {X} @tmp, i16 %k
  %v = load i8, {X} %q
  %h = load i16, {X} @hash
  %up = shl i16 %h, 1
  %top = lshr i16 %h, 15
  %rot = or i16 %up, %top
  %word = zext i8 %v to i16
  %h2 = add i16 %rot, %word
  store i16 %h2, {X} @hash
  %k2 = add i16 %k, 1
  %last = icmp eq i16 %k2, %n
  br i1 %last, label %next, label %b
next:
  %i2 = add i16 %i, STEP
  %left2 = lshr i16 %left, 1
  %end = icmp eq i16 %left2, 0
  br i1 %end, label %d, label %l
d:
  %sum = load i16, {X} @hash
  %at = load i16, {X} @pos
  %o = getelementptr i8, {X} inttoptr (i16 31744 to {X}), i16 %at
  store i16 %sum, {X} %o, align 1
  %at2 = add i16 %at, 2
  store i16 %at2, {X} @pos
  ret void
}}
"""


def constants(name, w):
    """The constants that a case uses for the last operand, besides the operand from the table."""
    if name in ('shl', 'lshr', 'ashr', 'rotl'):
        return range(w) if w <= 16 else (1, 7, 8, 16, 31, w - 1)
    if name in ('udiv', 'urem', 'sdiv', 'srem') and w > 1:
        return 1, 3, 10, 16, U(-1, w), U(-8, w)
    if name == 'mul' and w > 1:
        return 3, 16, 85, U(-10, w)
    if name in ('icmp.eq', 'icmp.ult', 'icmp.sgt') and w > 1:
        return 0, U(-1, w)
    return ()


def rows(group, rng, args):
    """The operands of a case. Each width and f32 use the low bytes."""
    if group == 'shift':
        return [[random_int(rng, 128), rng.randrange(8 << k % 5)] for k in range(ROWS)]
    if group.startswith('f32'):
        ints = 6 if group == 'f32-convert' else 0
        return [[random_float(rng, None) | rng.getrandbits(96) << 32 if k >= ints else random_int(rng, 128)
                 for _ in range(args)] for k in range(ROWS)]
    return [operands(Op('', None, args), '', 128, rng) for _ in range(ROWS)]


def numbered(ir, n):
    """The same with names and labels of its own, except for the operands."""
    ir = re.sub(r'%(?![abc]\b)([a-z]\w*)', rf'%\1.{n}', ir)
    ir = re.sub(r'(?m)^(\w+):$', rf'\1.{n}:', ir)
    return f'br label %e.{n}\ne.{n}:\n{ir}' if 'label' in ir else ir


def write():
    folder = run.HERE / 'cases/ops'
    folder.mkdir(exist_ok=True)
    for group in dict.fromkeys(o.group for o in OPS.values()):
        rng = random.Random(group)
        # Operations of one width that are defined for the same operands share a function, but only as many as the stack
        # has room for.
        parts = {}
        for (name, w), o in OPS.items():
            if o.group == group:
                for c in [None, *constants(name, w)]:
                    kind = o.of, w, o.ok
                    number = sum(size(bits(o.ret, w)) for key, part in parts.items() if key[:3] == kind for _, o, _ in part)
                    parts.setdefault((*kind, number // 32 if w in (64, 128) else 0), []).append(
                        (name, o, {} if c is None else {o.args - 1: c}))
        args = max(o.args for part in parts.values() for _, o, _ in part)
        entries = rows(group, rng, args)
        text, calls, want, room = [], [], b'', 0
        for (of, w, *_), part in parts.items():
            lines, offset = [], 0
            for n, (_, o, const) in enumerate(part):
                ir, t = numbered(body(o, w, const)[0], n), typed(o.ret, w)
                if o.ret == 'f':
                    ir += (f'\n%nan.{n} = fcmp uno float %r.{n}, %r.{n}\n'
                           f'%s.{n} = select i1 %nan.{n}, float bitcast (i32 {NAN} to float), float %r.{n}')
                lines.append(f'{ir}\nstore {t} %{"s" if o.ret == "f" else "r"}.{n}, {X} getelementptr (i8, {X} @tmp, '
                             f'i16 {offset}), align 1')
                offset += size(bits(o.ret, w))
            mask = total = 0
            for k, row in enumerate(entries):
                operand = [U(x, bits(of, w)) for x in row]
                values = [[const.get(i, x) for i, x in enumerate(operand[:o.args])] for _, o, const in part]
                if all(o.ok is None or o.ok(*v, w) for (_, o, _), v in zip(part, values)):
                    mask |= 1 << k
                    for (_, o, _), v in zip(part, values):
                        r = result(o, w, v)
                        for x in (NAN if o.ret == 'f' and is_nan(r) else r).to_bytes(size(bits(o.ret, w)), 'little'):
                            total = U((total << 1 | total >> 15) + x, 16)
            assert mask, (group, w, part[0][0])
            label = f'{group}.{len(calls)}'
            text.append(f'; {" ".join(dict.fromkeys(name for name, *_ in part))}\ndefine internal void @{label}({X} %in) noinline {{\n'
                        + loads(typed(of, w), range(max(o.args for _, o, _ in part)), STRIDE) + '\n'.join(lines)
                        + '\nret void\n}\n')
            calls.append(f'  call void @each(ptr @{label}, i16 {offset}, i16 {mask})\n')
            want += total.to_bytes(2, 'little')
            room = max(room, offset)
        (folder / f'{group}.ll').write_text(
            '; Written by corpus/ops.py --write. Each two bytes are the checksum of the results of one function. To find the\n'
            '; operation that is wrong, run corpus/ops.py with its name.\n'
            f'; RUN: => {want.hex(" ")}\n{HEAD}'
            + table(b''.join(x.to_bytes(STRIDE, 'little') for row in entries for x in row))
            + f'@tmp = internal addrspace(4) global [{room} x i8] zeroinitializer\n'
            + DRIVER.replace('STEP', str(STRIDE * args)) + '\n' + '\n'.join(text)
            + f'\ndefine void @run_tests() {{\n  store i16 0, {X} @pos\n{"".join(calls)}  ret void\n}}\n')


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--write', action='store_true')
    ap.add_argument('-O', default='02')
    ap.add_argument('-j', type=int, default=8)
    ap.add_argument('-m', default='vclf')
    ap.add_argument('-s', type=int, default=1)
    ap.add_argument('-b', type=int, default=0)
    ap.add_argument('-r', type=run.registers, default=run.REGISTERS)
    ap.add_argument('-k', type=pathlib.Path)
    ap.add_argument('regex', nargs='?', default='')
    a = ap.parse_args()
    if a.write:
        return write()
    run.REGISTERS = a.r
    with tempfile.TemporaryDirectory() as tmp, concurrent.futures.ThreadPoolExecutor(a.j) as pool:
        base = (a.k or pathlib.Path(tmp)).resolve()
        jobs = [(k, m, level, seed, base) for k in OPS if re.match(a.regex, f'{k[0]}.{k[1]}') for m in a.m for level in a.O
                for seed in range(a.b, a.b + a.s)]
        bad = done = refused = 0
        for ((name, w), mode, level, seed, _), wrong in zip(jobs, pool.map(check, jobs)):
            done += wrong is not None
            if wrong == run.TOO_FEW:
                refused += 1
            elif wrong:
                bad += 1
                print(f'FAIL {name}.{w} mode {mode} -O{level} seed {seed}: {wrong}')
    print(f'{done - bad - refused} of {done} pass' + (f', {refused} need more virtual registers' if refused else ''))
    raise SystemExit(bad > 0)


if __name__ == '__main__':
    main()
