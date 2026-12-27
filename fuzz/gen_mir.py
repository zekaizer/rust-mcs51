"""Random machine functions for the MCS51 passes that run after register allocation.

    gen_mir.py SEED [COUNT]     a .mir file with COUNT functions f0, f1, ..., by default 20

They have several blocks and loops, keep values in registers of every kind across blocks, call functions, and access
memory of every kind, volatile and not. Most of the code is made of the sequences that the peepholes look for, with other
instructions before, behind and at times between them; whether a value is read later, in the same block or in another one,
is chance. The flags `killed` and `dead` and the live-ins are correct, but flags may be missing, as LLVM allows.

The functions of some files look as they do right behind register allocation: with COPY, stack slots and call frames, for the
passes from there on. A comment behind such an instruction has the plain ones that do the same, with a static variable for
the slots; `plain` puts them in its place.

`compare` runs two builds of such a file and says how they differ. What a call reads and returns, and which registers
count at the end of a function, is in the text of the file: the operands of LCALL and RET_NOA.
"""
import random, re, sys

from cpu import Cpu, Endless, Undefined, noise

DIRECT = {'a': 0xe0, 'b': 0xf0, 'dpl': 0x82, 'dph': 0x83, 'c': 'c', **{f'r{n}': n for n in range(8)},
          **{f'im{n}': 0x30 + n for n in range(24)}}
GPR = ['r0', 'r2', 'r3', 'r4', 'r5', 'r6', 'r7']        # R1 belongs to the frame code
IMAG = [f'im{n}' for n in range(24)]
SCRATCH = ['a', 'b', 'c', 'dpl', 'dph', 'r0', 'r1', *IMAG[:8]]      # what a call changes
# What functions get in registers, return there and keep for their caller; in the calling convention of LLVM and in that of SDCC.
ARGUMENTS = [['r4', 'r5', 'r6', 'r7', *IMAG[:8]], ['a', 'b', 'dptr', 'r4', 'r5', 'r6', 'r7']]
RESULTS = [['a', *IMAG[:8]], ['a', 'b', 'dptr', 'r4', 'r5', 'r6', 'r7']]
KEPT = [[*(f'r{n}' for n in range(2, 8)), *IMAG[8:]], IMAG[8:]]
RESERVED = {'r1', 'dpl', 'dph', 'sp'}
# Name, address space and size of the variables. Those with a v are volatile.
MEMORY = {'dg': (1, 8), 'dv': (1, 4), 'ig': (2, 8), 'iv': (2, 4), 'xg': (4, 16), 'xv': (4, 8)}
PORTS = [0x80, 0x90, 0xa0, 0xb0]
# With this register mask a call changes R2 to R7 too: the calling convention of SDCC.
MASK, MASKED = 'csr_mcs51_sdcc', ['r2', 'r3', 'r4', 'r5', 'r6', 'r7']
# {D x} and {U x} are registers that an instruction writes and reads as operands, {ID x} and {IU x} those that it writes and
# reads besides. {MD x}: the same as ID, but without an operand if nothing reads the value, since the mask says enough.
# {XD x}: the same as ID, but the value that it leaves is not known.
OPERAND = re.compile(r'(, )?\{(D|U|ID|IU|MD|XD) (\w+)\}')
PAIR = {f'ip{n}': (f'im{2 * n}', f'im{2 * n + 1}') for n in range(12)}


def parts(reg):
    return ('dpl', 'dph') if reg == 'dptr' else PAIR.get(reg, (reg,))


class Ins:
    """One instruction. `plain` are the ones that do the same behind the passes that remove such an instruction."""
    def __init__(self, text, volatile=None, plain=None):
        self.text, self.plain = text, plain
        if volatile is not None:    # an access to memory: 'load', 'store' or both
            kind, space, changing = volatile
            both = [f'({"volatile " if changing else ""}{k} (s8), addrspace {space})' for k in kind.split()]
            self.text += ' :: ' + ', '.join(both)
        found = [(k, r) for _, k, r in OPERAND.findall(text)]
        self.reads = {p for k, r in found if k in ('U', 'IU') for p in parts(r)}
        self.unknown = {r for k, r in found if k == 'XD'}
        self.writes = self.unknown | {p for k, r in found if k in ('D', 'ID', 'MD') for p in parts(r)}

    def show(self, live_after, flags):
        """The text, with `killed` and `dead` where `flags` agrees."""
        seen = set()

        def bare(m):
            comma, kind, reg = m.groups()
            return (comma or '') + {'D': '', 'U': '', 'IU': 'implicit '}.get(kind, 'implicit-def ') + '$' + reg

        def operand(m):
            comma, kind, reg = m.groups()
            live = any(p in live_after for p in parts(reg))
            if kind == 'MD' and not live:
                return ''
            if kind in ('U', 'IU'):
                last = not (live and not self.writes >= set(parts(reg))) and reg not in seen
                seen.add(reg)
                word = 'killed ' if last and reg not in RESERVED and flags() else ''
            else:
                word = 'dead ' if not live and reg != 'sp' and flags() else ''
            return (comma or '') + {'D': '', 'U': '', 'IU': 'implicit '}.get(kind, 'implicit-def ') + word + '$' + reg
        text = OPERAND.sub(operand, self.text)
        if self.plain is None:
            return text
        return text + PLAIN + NEXT.join(OPERAND.sub(bare, p) for p in self.plain)


class Call(Ins):
    """A call returns what is read later of the registers that it changes. The number at the end of its name is that of the
    bytes on the stack that it gets."""
    def __init__(self, name, reads, masked):
        changes = [f'{{ID {r}}}' for r in ['a', 'b', 'c', 'dptr', 'sp', 'r0', 'r1', *IMAG[:8]]]
        super().__init__(f'LCALL @{name}, ' + ', '.join([MASK] * masked + changes) + ''.join(
            f', {{MD {r}}}' for r in MASKED * masked) + ''.join(f', {{IU {r}}}' for r in ['sp', *reads]))


class OwnCall(Call):
    """A call of a function of the file. The plain functions save nothing, so there the call does it."""
    def __init__(self, callee):
        super().__init__(callee.name, sorted(callee.start[0] - {'sp'}), callee.sdcc)
        self.kept = KEPT[callee.sdcc]
        self.unknown = self.writes - {p for r in callee.results for p in parts(r)} - {'sp'}

    def set_plain(self, live_after):
        kept = [r for r in self.kept if r in live_after]
        self.plain = [f'PUSH_DIRECT {DIRECT[r]}, {{ID sp}}, {{IU sp}}, {{IU {r}}}' for r in kept] + [self.text] + [
            f'POP_DIRECT {DIRECT[r]}, {{ID sp}}, {{IU sp}}, {{ID {r}}}' for r in reversed(kept)]


PLAIN, NEXT = '    ; plain: ', ' ;; '
SFRS = ', implicit-def $dptr, implicit-def $b'      # MOV to a direct address: it may be one of these


def plain(text):
    """The file with the plain instructions where it has others."""
    text = re.sub(r'(?m)^stack:\n(?:  .*\n)*| \(call-frame-size \d+\)', '', text)
    return re.sub(rf'(?m)^( *).*{PLAIN}(.*)$', lambda m: '\n'.join(m[1] + i for i in m[2].split(NEXT)), text)


def mov(to, source):
    """Copies a byte between any two of A, the registers and the virtual registers, as copyPhysReg does."""
    if to == 'a':
        return Ins(f'MOV_A_RN {{U {source}}}, {{ID a}}' if source in GPR + ['r1'] else f'{{D a}} = MOV_A_IM {{U {source}}}')
    if source == 'a':
        return Ins(f'{{D {to}}} = MOV_RN_A {{IU a}}' if to in GPR + ['r1'] else f'{{D {to}}} = MOV_IM_A {{U a}}')
    if to in IMAG:
        return Ins(f'{{D {to}}} = {"MOV_IM_IM" if source in IMAG else "MOV_IM_RN"} {{U {source}}}')
    if source in IMAG:
        return Ins(f'{{D {to}}} = MOV_RN_IM {{U {source}}}')
    return Ins(f'{{D {to}}} = MOV_RN_DIRECT {DIRECT[source]}, {{IU {source}}}')


def constant(to, value):
    if to == 'a':
        return Ins(f'{{D a}} = MOV_A_IMM {value}') if value else Ins('CLR_A {ID a}')
    return Ins(f'{{D {to}}} = {"MOV_IM_IMM" if to in IMAG else "MOV_RN_IMM"} {value}')


def alu(name, operand):
    """An operation on A with a constant or a register; ADDC and SUBB read the carry."""
    carry = ', {ID c}' * (name in ('ADD', 'ADDC', 'SUBB')), ', {IU c}' * (name in ('ADDC', 'SUBB'))
    end = f'{{ID a}}{carry[0]}, {{IU a}}{carry[1]}'
    if isinstance(operand, int):
        return Ins(f'{{D a}} = {name}_A_IMM {operand}, {end}')
    return Ins(f'{name}_A_{"IM" if operand in IMAG else "RN"} {{U {operand}}}, {end}')


def step(reg, up):
    if reg == 'a':
        return Ins(f'{"INC" if up else "DEC"}_A {{ID a}}, {{IU a}}')
    return Ins(f'{{D {reg}}} = {"INC" if up else "DEC"}_RN {{U {reg}}}')


def on_a(name):
    """RL_A and the like."""
    carry = name in ('RLC_A', 'RRC_A')
    return Ins(f'{name} {{ID a}}{", {ID c}" * carry}, {{IU a}}{", {IU c}" * carry}')


CLR_C, CPL_C, SETB_C = 'CLR_C {ID c}', 'CPL_C {ID c}, {IU c}', 'SETB_C {ID c}'


class Block:
    def __init__(self):
        self.code, self.end, self.successors = [], [], []
        self.within = 0     # the size of the call frame that it begins in


class Function:
    def __init__(self, rng, name, module):
        self.rng, self.name, self.module = rng, name, module
        # Few registers, or nothing meets.
        self.gprs = rng.sample(GPR, rng.randint(2, 4)) + ['r1'] * (rng.random() < .3 and not module.early)
        self.imags = rng.sample(IMAG, rng.randint(1, 4))
        self.interrupt = module.vectors < 5 and rng.random() < .1
        # Other functions of the file call the leaves, so these have variables of their own for the slots.
        self.leaf = module.early and not self.interrupt and rng.random() < .4
        self.statics = '@t' if self.leaf else '@s'
        if module.early:    # as register allocation leaves it
            self.frame, self.slots = 0, [rng.choice([1, 1, 2, 2, 3, 5]) for _ in range(rng.randint(1, 2 if self.leaf else 4))]
            pair = rng.randrange(12)
            self.imags = list(dict.fromkeys([f'im{2 * pair}', f'im{2 * pair + 1}', *self.imags]))
        else:
            self.frame, self.slots = rng.choice([0, 0, 1, 3, 6]), []
        self.plain = rng.random() < .85     # no instruction sees PSW
        self.sdcc = module.early and not self.interrupt and rng.random() < .3
        module.vectors += self.interrupt
        self.blocks = [Block() for _ in range(rng.randint(1, 6))]
        # A block that short branches do not reach across.
        self.far = rng.randrange(1, len(self.blocks) - 1) if len(self.blocks) > 3 and rng.random() < .15 else None
        for n, block in enumerate(self.blocks):
            self.fill(n, block)
        if self.slots and rng.random() < .3:
            self.divide()
        self.drop_unreachable()
        self.enter()
        self.finish()

    # Choices.

    def gpr(self, but=()):
        return self.rng.choice([r for r in self.gprs if r not in but] or [r for r in GPR if r not in but])

    def byte(self):
        return self.rng.choice(self.gprs + self.imags)

    def value(self):
        return self.rng.choice([0, 0, 1, 2, 3, 0x7f, 0x80, 0xff, self.rng.randrange(256)])

    def low(self):
        """A register among those that have the shorter instructions."""
        return self.gpr()

    # The state of a block while it is built: what R0, R1 and DPTR point to, and how many bytes are pushed.

    def emit(self, *code):
        for ins in code:
            if isinstance(ins, str):
                ins = Ins(ins)
            for r in ('r0', 'r1'):
                if r in ins.writes:
                    self.points[r] = None
            if ins.writes & {'dpl', 'dph'}:
                self.points['dptr'] = None
            self.code.append(ins)

    def access(self, name, offset):
        """A memory operand's place, kind and whether it is volatile."""
        return f'@{name}' + (f' + {offset}' if offset else ''), name.endswith('v')

    def fill(self, n, block):
        rng = self.rng
        self.code, self.points, self.pushed = block.code, dict.fromkeys(('r0', 'r1', 'dptr')), 0
        for _ in range(rng.choice([0, 1, 2, 3, 5, 8])):
            self.shape()
        if n == self.far:
            self.emit('INLINEASM &".space 125", 1')     # that many NOPs
        later = list(range(n + 1, len(self.blocks)))
        if not later or rng.random() < .1:
            block.end = [None]      # the return
            return
        if rng.random() < .25 and self.loop(n, block):
            return
        near = n + 1
        if rng.random() < .2:       # falls through, or jumps
            to = near if rng.random() < .5 else rng.choice(later)
            block.successors = [to]
            block.end = [] if to == near else [Ins(f'SJMP %bb.{to}')]
            return
        to = rng.choice(later) if rng.random() < .8 else rng.randrange(len(self.blocks))
        if self.far and rng.random() < .8:
            to = later[-1]
        branch = self.branch(to)
        other = rng.choice(later)
        if rng.random() < .8 or other == to:
            other = near
        block.end = [branch] + ([] if other == near else [Ins(f'SJMP %bb.{other}')])
        block.successors = list(dict.fromkeys([to, other]))

    def branch(self, to):
        rng = self.rng
        kind = rng.choice(['zero', 'zero', 'carry', 'bit', 'compare', 'mask', 'limit', 'equal', 'less', 'less'])
        if kind == 'zero':
            return Ins(f'{rng.choice(["JZ", "JNZ"])} %bb.{to}, {{IU a}}')
        if kind == 'carry':
            return Ins(f'{rng.choice(["JC", "JNC"])} %bb.{to}, {{IU c}}')
        if kind == 'bit':
            return Ins(f'{rng.choice(["JB", "JNB"])} {rng.randrange(0xe0, 0xe8)}, %bb.{to}, {{IU a}}')
        if kind == 'compare':
            return Ins(f'CJNE_RN {{U {self.gpr()}}}, {self.value()}, %bb.{to}, {{XD c}}')     # nothing compares with it
        if kind == 'equal':
            self.emit(*[mov('a', self.byte())][:rng.randrange(2)], alu('XRL', self.value()))
            return Ins(f'{rng.choice(["JZ", "JNZ"])} %bb.{to}, {{IU a}}')
        if kind == 'less':
            return self.less(to)
        power = 1 << rng.randrange(8)
        self.emit(mov('a', self.low()))
        if kind == 'mask':
            self.emit(alu('ANL', power))
        else:
            self.emit(CLR_C, alu('SUBB', power), constant('a', 0), on_a('RLC_A'))
        return Ins(f'{rng.choice(["JZ", "JNZ"])} %bb.{to}, {{IU a}}')

    def less(self, to):
        """Compares a number of one to three bytes with a constant, the last byte at times with its sign turned."""
        rng = self.rng
        self.emit(CLR_C)
        for _ in range(rng.randint(1, 3)):
            self.emit(*[mov('a', self.byte())][:rng.randrange(4)], *[alu('XRL', 0x80)][:rng.randrange(2)],
                      alu('SUBB', rng.choice([0, 0, 1, 0x7f, 0x80, 0xff, self.value()])))
            if rng.random() < .1:
                self.anything()
        if rng.random() < .5:
            return Ins(f'{rng.choice(["JC", "JNC"])} %bb.{to}, {{IU c}}')
        self.emit(*[CPL_C][:rng.randrange(2)], constant('a', 0), on_a('RLC_A'))
        return Ins(f'{rng.choice(["JZ", "JNZ"])} %bb.{to}, {{IU a}}')

    def loop(self, n, block):
        """A block that repeats itself until a register is zero."""
        rng = self.rng
        if n + 1 >= len(self.blocks) or n == 0:
            return False
        r = self.gpr()
        if any(r in i.reads | i.writes and re.search('PUSH|POP|IND|129|@|FRAMEADDR', i.text) for i in block.code):
            return False
        up = rng.random() < .5
        before = self.blocks[n - 1]
        if rng.random() < .8:
            start = constant(r, (-1 if up else 1) * rng.randint(1, 9) & 0xff)
            at = rng.randint(max(0, len(before.code) - 2), len(before.code))
            if any(r in i.reads | i.writes for i in before.code[at:]):
                at = len(before.code)
            before.code.insert(at, start)
        block.code[:] = [i for i in block.code if r not in i.writes and (r not in i.reads or rng.random() < .1)]
        self.emit(step(r, up), mov('a', r))
        block.end = [Ins(f'JNZ %bb.{n}, {{IU a}}')]
        block.successors = [n, n + 1]
        return True

    # Sequences of instructions.

    def shape(self):
        rng = self.rng
        name = rng.choice(EARLY_SHAPES if self.slots else SHAPES)
        start = len(self.code)
        getattr(self, name)()
        if rng.random() < .15 and len(self.code) - start > 1 and name not in ('stack_address', 'push', 'pointer', 'xdata', 'local', 'arguments'):
            # Something in the middle.
            code, self.code = self.code, []
            keep = dict(self.points)
            self.anything()
            middle, self.code = self.code, code
            at = rng.randrange(start + 1, len(code))
            code[at:at] = middle
            for r in keep:
                self.points[r] = keep[r] if self.points[r] == keep[r] else None

    def anything(self):
        rng = self.rng
        r = self.byte()
        self.emit(rng.choice([
            lambda: mov(r, 'a'), lambda: mov('a', r), lambda: mov(r, self.byte()), lambda: constant(r, self.value()),
            lambda: constant('a', self.value()), lambda: step('a', rng.random() < .5),
            lambda: step(self.gpr(), rng.random() < .5),
            lambda: alu(rng.choice(['ADD', 'ADDC', 'SUBB', 'ANL', 'ORL', 'XRL']), rng.choice([self.value(), r])),
            lambda: on_a(rng.choice(['RL_A', 'RR_A', 'RLC_A', 'RRC_A', 'SWAP_A', 'CPL_A'])),
            lambda: rng.choice([CLR_C, SETB_C, CPL_C]),
            lambda: f'MOV_C_BIT {rng.randrange(0xe0, 0xe8)}, {{ID c}}, {{IU a}}',
            lambda: 'MOV_B_A {ID b}, {IU a}', lambda: '{D a} = MOV_A_B {IU b}',
            lambda: 'MUL_AB {ID a}, {ID b}, {ID c}, {IU a}, {IU b}',
            lambda: f'{{D {(g := self.gpr())}}} = XCH_A_RN {{U {g}}}, {{ID a}}, {{IU a}}',
        ])())

    def call(self):
        leaves = [f for f in self.module.functions if f.leaf]
        if leaves and not self.leaf and self.rng.random() < .5:
            self.emit(OwnCall(self.rng.choice(leaves)))
        else:
            self.emit(self.module.call(self.rng, self.gprs + self.imags))

    def delayed_add(self):
        r = self.gpr()
        self.emit(mov(r, 'a'))
        if self.rng.random() < .3:
            self.anything()
        self.call()
        if self.rng.random() < .3:
            self.anything()
        self.emit(mov('a', r), alu('ADD', self.value()), mov(r, 'a'))

    def sign_mask(self):
        """Adds a byte or 0, by the bit in the carry."""
        self.emit(f'MOV_C_BIT {self.rng.randrange(0xe0, 0xe8)}, {{ID c}}, {{IU a}}', constant('a', 0), alu('SUBB', 0),
                  alu('ANL', self.gpr()), alu('ADD', self.gpr()), mov(self.gpr(), 'a'))

    def sign_fill(self):
        for _ in range(7):
            self.emit('MOV_C_BIT 231, {ID c}, {IU a}', on_a('RRC_A'))

    def masked_add(self):
        m, s = self.gpr(), self.gpr()
        self.emit(alu('ANL', self.gpr()), mov(m, 'a'), mov('a', s), alu('ADD', m), alu('ADD', self.value()), mov(s, 'a'))

    def round_trip(self):
        rng, r = self.rng, self.gpr()
        self.emit(mov(r, 'a'))
        if rng.random() < .5:
            self.emit(step(rng.choice([r, self.gpr()]), rng.random() < .5))
        self.emit(mov('a', r))
        if rng.random() < .5:
            self.emit(step('a', rng.random() < .5))

    def step_register(self):
        r = self.gpr()
        self.emit(mov('a', r), step('a', self.rng.random() < .5), mov(r, 'a'))

    def copies(self):
        r = self.gpr()
        self.emit(*self.rng.choice([[mov('a', r), mov(r, 'a')], [mov(r, 'a'), mov('a', r)]]))

    def constant_through_register(self):
        r = self.gpr()
        self.emit(constant(r, self.value()), mov('a', r))

    def constants(self):
        value = self.value()
        for _ in range(self.rng.randint(2, 5)):
            self.emit(constant(self.byte(), value if self.rng.random() < .8 else self.value()))

    def neutral(self):
        self.emit(self.rng.choice([alu('XRL', 0), Ins(f'{{D a}} = MOV_A_IMM {self.value()}')]))

    def xdata(self):
        """Accesses to neighbours in XDATA."""
        rng = self.rng
        name = rng.choice(['xg', 'xg', 'xv'])
        size = MEMORY[name][1]
        offset = rng.randrange(size)
        for _ in range(rng.randint(1, 4)):
            place, changing = self.access(name, offset)
            if self.points['dptr'] == (name, offset - 1) and rng.random() < .3:
                self.emit('INC_DPTR {ID dptr}, {IU dptr}')
            else:
                self.emit(f'{{D dptr}} = MOV_DPTR_XDATA_IMM {place}')
            self.points['dptr'] = name, offset
            if rng.random() < .5:
                self.emit(Ins('MOVX_ADPTR {ID a}, {IU dptr}', ('load', 4, changing)))
                if rng.random() < .5:
                    self.emit(mov(self.byte(), 'a'))
            elif rng.random() < .8:
                if rng.random() < .5:
                    self.emit(mov('a', self.byte()))
                self.emit(Ins('MOVX_DPTRA {IU a}, {IU dptr}', ('store', 4, changing)))
            offset = min(max(offset + rng.choice([1, 1, 1, 0, -1, 2]), 0), size - 1)

    def number(self):
        """A constant in DPTR."""
        for _ in range(self.rng.randint(1, 2)):
            self.emit(f'{{D dptr}} = MOV_DPTR_IMM {0x12ff + self.rng.randrange(4)}')
            if self.rng.random() < .8:
                self.emit(f'{{D a}} = MOV_A_DIRECT {DIRECT[self.rng.choice(["dpl", "dph"])]}, {{IU dptr}}', mov(self.byte(), 'a'))

    def dptr_bytes(self):
        """A byte that passes through DPTR."""
        rng = self.rng
        read = lambda half: Ins(f'{{D a}} = MOV_A_DIRECT {DIRECT[half]}, {{IU dptr}}')

        def write(half):
            ins = Ins(f'MOV_DIRECT_A {DIRECT[half]}, {{ID dptr}}, {{ID b}}, {{IU a}}')
            ins.writes = {half, 'b'}
            return ins
        kind = rng.randrange(3)
        if kind == 0:
            self.emit(mov('a', self.gpr()), write('dph'), read('dph'), write('dpl'), constant('a', 0), write('dph'),
                      read('dpl'), mov(self.gpr(), 'a'))
        elif kind == 1:
            half = rng.choice(['dpl', 'dph'])
            self.emit(write(half) if rng.random() < .5 else f'MOV_{half.upper()}_A {{ID {half}}}, {{IU a}}')
        else:
            self.emit(mov('a', self.gpr()), read('dph'))

    def internal(self):
        """Direct accesses to internal RAM and to ports."""
        rng = self.rng
        if rng.random() < .6:
            name = rng.choice(['dg', 'dv'])
            place, changing = self.access(name, rng.randrange(MEMORY[name][1]))
            space = 1
        else:
            port, changing, space = rng.choice(PORTS), True, 7
            place = port if rng.random() < .7 else '@port'
        load = Ins(f'{{D a}} = MOV_A_DIRECT {place}', ('load', space, changing))
        store = Ins(f'MOV_DIRECT_A {place}, {{ID dptr}}, {{ID b}}, {{IU a}}', ('store', space, changing))
        kind = rng.randrange(6)
        if kind < 2:
            self.emit(load, step('a', rng.random() < .8), store)
        elif kind == 2:
            self.emit(load)
        elif kind == 3:
            self.emit(store)
        elif space == 7:
            self.emit(Ins(f'{rng.choice(["SETB", "CLR"])}_BIT {port + rng.randrange(8)}', ('store', 7, True)))
        else:
            r = self.imags[0]
            self.emit(Ins(f'MOV_DIRECT_IM {place}, {{U {r}}}', ('store', space, changing)))

    def pointer_to(self, name, offset, r):
        """Loads R0 or R1 with the address of a variable."""
        self.emit(f'{{D {r}}} = MOV_RN_IMM {self.access(name, offset)[0]}')
        self.points[r] = name, offset

    def pointer(self):
        """Accesses through R0 or R1."""
        rng = self.rng
        r = rng.choice(['r0', 'r0', 'r1'])
        for _ in range(rng.randint(1, 3)):
            name = rng.choice(['ig', 'ig', 'iv'])
            self.pointer_to(name, rng.randrange(MEMORY[name][1]), r)
            self.through(r, 2, name.endswith('v'))
            if rng.random() < .2 and self.points[r][1] + 1 < MEMORY[name][1]:
                offset = self.points[r][1]
                self.emit(step(r, True))
                self.points[r] = name, offset + 1
                self.through(r, 2, name.endswith('v'))

    def through(self, r, space, changing):
        """Reads or writes what R0 or R1 points to."""
        rng, keep = self.rng, self.points[r]
        load = Ins(f'MOV_A_IND_RI {{U {r}}}, {{ID a}}', ('load', space, changing))
        store = Ins(f'MOV_IND_RI_A {{U {r}}}, {{IU a}}', ('store', space, changing))
        kind = rng.randrange(5)
        if kind == 0:
            self.emit(load, step('a', True), store)
        elif kind == 1 and r == 'r1':
            im = self.imags[0]
            self.emit(rng.choice([Ins(f'{{D {im}}} = MOV_IM_R1_IND {{IU r1}}', ('load', space, changing)),
                                  Ins(f'MOV_R1_IND_IM {{U {im}}}, {{IU r1}}', ('store', space, changing))]))
        elif kind < 3:
            self.emit(load)
        else:
            self.emit(store)
        self.points[r] = keep

    def stack_address(self):
        """Computes addresses of the frame from SP."""
        if not self.frame:
            return self.step_register()
        rng = self.rng
        for _ in range(rng.randint(1, 3)):
            r = rng.choice(['r1', 'r1', 'r0'])
            slot = rng.randrange(self.frame)
            offset = slot - (self.frame - 1) - self.pushed
            if rng.random() < .5:
                self.emit(f'{{D {r}}} = MOV_RN_DIRECT 129', *[step(r, False)] * -offset)
            else:
                self.emit(rng.choice(['{D a} = MOV_A_DIRECT 129', '{D a} = MOV_A_SP {IU sp}']), alu('ADD', offset & 0xff),
                          mov(r, 'a'))
            self.points[r] = 'frame', slot
            if rng.random() < .8:
                self.through(r, 2, False)
            if rng.random() < .3 and slot + 1 < self.frame:
                self.emit(*[step(r, True)] if rng.random() < .5 else [mov('a', r), step('a', True), mov(r, 'a')])
                self.points[r] = 'frame', slot + 1
                self.through(r, 2, False)

    def push(self):
        """Saves A or a register around something."""
        if self.pushed > 2:
            return
        r = self.rng.choice(['a', 'c', *self.gprs])
        if r == 'c':
            save, restore = 'PUSH_PSW {ID sp}, {IU sp}, {IU c}', 'POP_PSW {ID sp}, {IU sp}, {ID c}'
        else:
            save = f'PUSH_DIRECT {DIRECT[r]}, {{ID sp}}, {{IU sp}}, {{IU {r}}}'
            restore = f'POP_DIRECT {DIRECT[r]}, {{ID sp}}, {{IU sp}}, {{ID {r}}}'
        self.emit(save)
        self.pushed += 1
        for _ in range(self.rng.randint(0, 2)):
            self.shape()
        self.pushed -= 1
        self.emit(restore)

    # What there is right behind register allocation only.

    def slot(self, size):
        """A place of `size` bytes in a slot: the operands, the address of its copy in the plain functions, and a memory
        operand."""
        rng = self.rng
        n = rng.choice([n for n, s in enumerate(self.slots) if s >= size] or [None])
        if n is None:
            return None
        offset = rng.randint(0, self.slots[n] - size) if self.slots[n] > 2 else 0
        first = sum(self.slots[:n]) + offset
        where = f'%stack.{n}' + f' + {offset}' * bool(offset)
        return (f'%stack.{n}, {offset}', [f'{self.statics} + {first + k}' for k in range(size)],
                {'load': f' :: (load (s{8 * size}) from {where})', 'store': f' :: (store (s{8 * size}) into {where})'})

    def spill(self):
        """Saves a register in a slot, or takes one from there. A slot of one or two bytes is one for spills."""
        rng = self.rng
        r = rng.choice(['a', 'a', 'pair', 'pair', *self.gprs, *self.imags])
        if not (at := self.slot(2 if r == 'pair' else 1)):
            return
        place, copies, access = at
        store = rng.random() < .5
        end = ', {XD r1}, {IU sp}' + access['store' if store else 'load']
        if r == 'pair':
            r = rng.choice([p for p, halves in PAIR.items() if halves[0] in self.imags and halves[1] in self.imags])
            half = PAIR[r]
            save = Ins(f'SPILL_STORE16 {place}, {{U {r}}}, {{XD r1}}, {{IU sp}}' + access['store'],
                       plain=[f'MOV_DIRECT_IM {c}, {{U {h}}}' for c, h in zip(copies, half)])
            load = Ins(f'{{D {r}}} = SPILL_LOAD16 {place}, {{XD r1}}, {{IU sp}}' + access['load'],
                       plain=[f'{{D {h}}} = MOV_IM_DIRECT {c}' for c, h in zip(copies, half)])
            self.emit(*rng.choice([[save], [load], [load, save]]))
        elif r == 'a' and store:
            self.emit(Ins(f'SPILL_STORE_A8 {place}, {{U a}}, {{XD r1}}, {{ID sp}}, implicit $psw, implicit $r1, {{IU sp}}'
                          + access['store'], plain=[f'MOV_DIRECT_A {copies[0]}{SFRS}, {{IU a}}']))
        elif r == 'a':
            self.emit(Ins(f'{{D a}} = SPILL_LOAD_A8 {place}, {{ID a}}{end}', plain=[f'{{D a}} = MOV_A_DIRECT {copies[0]}']))
        else:
            kind = '_IM' if r in IMAG else rng.choice(['8', '_INDIRECT8']) if r == 'r0' else '8'
            form = 'IM' if r in IMAG else 'RN'
            if store:
                self.emit(Ins(f'SPILL_STORE{kind} {place}, {{U {r}}}{end}',
                              plain=[f'MOV_DIRECT_{form} {copies[0]}, {{U {r}}}' + SFRS * (form == 'RN')]))
            else:
                self.emit(Ins(f'{{D {r}}} = SPILL_LOAD{kind} {place}{end}', plain=[f'{{D {r}}} = MOV_{form}_DIRECT {copies[0]}']))

    def local(self):
        """An access to a variable on the stack."""
        rng = self.rng
        place, copies, access = self.slot(1)
        r, changed = self.gpr(), ', {XD a}, {XD r1}, {XD c}, {IU sp}'
        kind = rng.randrange(3)
        if kind == 0:
            self.emit(Ins(f'{{D {r}}} = LOAD_FRAME8 {place}{changed}{access["load"]}',
                          plain=[f'{{D {r}}} = MOV_RN_DIRECT {copies[0]}']))
        elif kind == 1:
            self.emit(Ins(f'STORE_FRAME8 {place}, {{U {r}}}{changed}{access["store"]}',
                          plain=[f'MOV_DIRECT_RN {copies[0]}, {{U {r}}}{SFRS}']))
        else:       # The address itself differs, so nothing may see it.
            self.emit(Ins(f'{{D {r}}} = FRAMEADDR8 {place}{changed}', plain=[f'{{D {r}}} = MOV_RN_IMM {copies[0]}']))
            if r != 'r0':
                self.emit(self.copy('r0', r))
            self.points['r0'] = 'frame', 0
            self.through('r0', 2, False)
            self.emit(constant(r, self.value()), constant('r0', self.value()))

    def copy(self, to, source):
        moves = [mov(*bytes) for bytes in zip(parts(to), parts(source))]
        return Ins(f'{{D {to}}} = COPY {{U {source}}}', plain=[m.text for m in moves])

    def moves(self):
        rng = self.rng
        for _ in range(rng.randint(1, 3)):
            pairs = [p for p, halves in PAIR.items() if halves[0] in self.imags and halves[1] in self.imags]
            if rng.random() < .2:
                value = rng.choice([0, 0x101, 0x1234, 0xffff])
                r = rng.choice(pairs)
                self.emit(Ins(f'{{D {r}}} = LDI16 {value}',
                              plain=[f'{{D {h}}} = MOV_IM_IMM {value >> 8 * n & 255}' for n, h in enumerate(PAIR[r])]))
            elif rng.random() < .3:
                r = rng.choice(list(PAIR))
                self.emit(self.copy(*rng.choice([(r, pairs[0]), (pairs[0], pairs[-1])])))
            else:
                a, b = self.byte(), rng.choice(['a', self.byte()])
                self.emit(self.copy(*rng.choice([(a, b), (b, a)])))

    def arguments(self):
        """A call with bytes on the stack."""
        rng = self.rng
        if self.pushed:
            return
        count = rng.randint(1, 4)
        self.emit(Ins(f'ADJCALLSTACKDOWN {count}, 0, {{ID sp}}, {{IU sp}}', plain=[]))
        for self.pushed in range(1, count + 1):
            for _ in range(rng.choice([0, 0, 1, 2])):
                rng.choice([self.spill, self.local, self.moves, self.anything])()
            r = rng.choice(['a', *self.gprs, *self.imags])
            self.emit(f'PUSH_IM {{U {r}}}, {{ID sp}}, {{IU sp}}' if r in IMAG else
                      f'PUSH_DIRECT {DIRECT[r]}, {{ID sp}}, {{IU sp}}, {{IU {r}}}')
        for _ in range(rng.choice([0, 0, 1, 2])):
            rng.choice([self.spill, self.moves])()
        self.emit(self.module.call(rng, self.gprs + self.imags, count))
        self.emit(*['POP_ARG_SP 129, {ID sp}, {IU sp}'] * count)
        self.emit(Ins(f'ADJCALLSTACKUP {count}, 0, {{ID sp}}, {{IU sp}}', plain=[]))
        self.pushed = 0

    def status(self):
        """Reads PSW. Then no pass may change the flags that LLVM does not know."""
        if not self.plain:
            self.emit(Ins('{D a} = MOV_A_DIRECT 208, {IU c}', ('load', 7, True)), alu('ANL', 0x80))

    # The frame, and what is missing for a valid function.

    def renumber(self, new):
        for b in self.blocks:
            b.successors = [new[s] for s in b.successors]
            b.end = [i and Ins(re.sub(r'%bb\.(\d+)', lambda m: f'%bb.{new[int(m[1])]}', i.text)) for i in b.end]

    def divide(self):
        """Lets a branch skip something between the arguments of a call, so that blocks begin within a call frame."""
        rng = self.rng
        depth = lambda code: sum(i.text.startswith('ADJCALLSTACKDOWN') - i.text.startswith('ADJCALLSTACKUP') for i in code)
        inside = [(n, k) for n, b in enumerate(self.blocks) for k in range(len(b.code)) if depth(b.code[:k])]
        if not inside:
            return
        n, k = rng.choice(inside)
        self.renumber({m: m + 2 * (m > n) for m in range(len(self.blocks))})
        head, middle, tail = self.blocks[n], Block(), Block()
        tail.code, tail.end, tail.successors = head.code[k:], head.end, head.successors
        head.code = head.code[:k]
        head.end, head.successors = [Ins(f'{rng.choice(["JZ", "JNZ"])} %bb.{n + 2}, {{IU a}}')], [n + 2, n + 1]
        self.code, middle.successors = middle.code, [n + 2]
        for _ in range(rng.randint(1, 3)):
            rng.choice([self.spill, self.moves])()
        # The address of a slot is not the same in the plain functions, so it must not go anywhere.
        pointers = {'r0'}.union(*(i.writes for i in head.code + tail.code if 'FRAMEADDR8' in i.text)) - {'a'}
        middle.code = [i for i in middle.code if not pointers & (i.reads | i.writes)]
        middle.within = tail.within = next(int(i.text.split()[1][:-1]) for i in reversed(head.code)
                                           if i.text.startswith('ADJCALLSTACKDOWN'))
        self.blocks[n + 1:n + 1] = [middle, tail]

    def reachable(self, start):
        seen, todo = set(start), list(start)
        while todo:
            todo += (new := set(self.blocks[todo.pop()].successors) - seen)
            seen |= new
        return seen

    def drop_unreachable(self):
        seen = self.reachable([0])
        self.blocks = [b for n, b in enumerate(self.blocks) if n in seen]
        self.renumber({s: n for n, s in enumerate(sorted(seen))})

    def enter(self):
        """Allocates the frame and gives it values; the returns release it."""
        if self.frame or self.slots or self.interrupt:
            up = [Ins('INC_DIRECT 129, {ID sp}, {IU sp}')] * self.frame
            fill = [Ins(f'{{D r1}} = MOV_RN_DIRECT 129')] * bool(self.frame)
            for n in range(self.frame):
                fill += [Ins('MOV_R1_IND_IMM %d, {IU r1}' % (n * 37 + 5 & 0xff)), step('r1', False)]
            if any(0 in b.successors for b in self.blocks):     # the first block must run once
                self.renumber({n: n + 1 for n in range(len(self.blocks))})
                self.blocks.insert(0, Block())
                self.blocks[0].successors = [1]
            for n, size in enumerate(self.slots):
                for k in range(size):
                    copy = f'{self.statics} + {sum(self.slots[:n]) + k}'
                    fill += [constant('r0', n * 37 + k + 5), Ins(
                        f'STORE_FRAME8 %stack.{n}, {k}, {{U r0}}, {{XD a}}, {{XD r1}}, {{XD c}}, {{IU sp}} :: (store (s8) into '
                        f'%stack.{n}' + f' + {k}' * bool(k) + ')', plain=[f'MOV_DIRECT_IMM {copy}, {n * 37 + k + 5}{SFRS}'])]
            self.blocks[0].code[:0] = up + fill
        rng = self.rng
        outputs = rng.sample(['a', 'b', 'c', 'dptr'], rng.randint(0, 2)) + \
            [r for r in self.gprs + self.imags if rng.random() < .5]
        self.results = results = [r for r in outputs if r in RESULTS[self.sdcc]] if self.slots else outputs
        returns = Ins('RETI' if self.interrupt else
                      ' '.join(['RET_NOA', ', '.join(f'{{IU {r}}}' for r in results)]).strip())
        if self.slots and results == ['a'] and not self.interrupt:
            r = rng.choice([*self.gprs, 'r0'])
            returns = Ins(f'RET_A {{U {r}}}', plain=[f'MOV_A_RN {{U {r}}}, {{ID a}}', 'RET_NOA {IU a}'])
        for block in self.blocks:
            if block.end == [None]:
                if self.slots:      # The caller gets its registers back, so another call shows their values.
                    block.code.append(self.module.call(rng, [], reads=outputs))
                block.end = [Ins('DEC_DIRECT 129, {ID sp}, {IU sp}')] * self.frame + [returns]

    def live(self):
        """The registers that are live at the end of each block, and after each instruction."""
        start = [set() for _ in self.blocks]
        changed = True
        while changed:
            changed = False
            for n in reversed(range(len(self.blocks))):
                b = self.blocks[n]
                now = set().union(*(start[s] for s in b.successors))
                for ins in reversed(b.code + b.end):
                    now = now - ins.writes | ins.reads
                changed |= now != start[n]
                start[n] = now
        after = []
        for b in self.blocks:
            now = set().union(*(start[s] for s in b.successors))
            rows = []
            for ins in reversed(b.code + b.end):
                rows.append(now)
                now = now - ins.writes | ins.reads
            after.append(rows[::-1])
        return start, after

    def finish(self):
        """Gives registers a new value where they have none that is known and it is read later. LLVM takes a write to a
        direct address for one of B and DPTR as well."""
        for n, b in enumerate(self.blocks):
            for ins, live in zip(b.end, self.live()[1][n][len(b.code):]):
                for s in b.successors:
                    if 'c' in ins.unknown & live:
                        self.blocks[s].code.insert(0, CONSTANTS['c'])
        for n, b in enumerate(self.blocks):
            for k in range(len(b.code) - 1, -1, -1):
                if b.code[k].text.startswith('MOV_DIRECT_A'):
                    live = self.live()[1][n][k] & b.code[k].writes
                    fresh = []
                    if 'b' in live:
                        fresh = [Ins('MOV_DIRECT_IMM 240, %d, {ID dptr}, {ID b}' % self.value())]
                    if live & {'dpl', 'dph'} or fresh:
                        fresh += [Ins('{D dptr} = MOV_DPTR_IMM %d' % (self.value() * 257))]
                    b.code[k + 1:k + 1] = fresh
                elif b.code[k].unknown:
                    b.code[k + 1:k + 1] = self.fresh(self.live()[1][n][k] & b.code[k].unknown)
        known = set() if self.interrupt else {p for r in ARGUMENTS[self.sdcc] for p in parts(r)} if self.slots else set(DIRECT)
        self.blocks[0].code[:0] = self.fresh(self.live()[0][0] - known - {'sp'})
        # DPTR is in no list of live-ins, so MachineLICM moves loads of constants out of loops that need its old value. The
        # instruction selection leaves nothing in DPTR around a loop.
        for n, b in enumerate(self.blocks if self.slots else []):
            beyond = self.reachable(b.successors)
            if n in beyond and any(n in p.successors for m, p in enumerate(self.blocks) if m not in beyond):
                b.code[:0] = self.fresh(self.live()[0][n] & {'dpl', 'dph'})
        self.start, self.after = self.live()
        for b, rows in zip(self.blocks, self.after):
            for ins, live in zip(b.code, rows):
                if isinstance(ins, OwnCall):
                    ins.set_plain(live)

    def fresh(self, registers):
        dptr = [Ins(f'{{D dptr}} = MOV_DPTR_IMM {self.value() * 257}')] * bool(registers & {'dpl', 'dph'})
        return [CONSTANTS[r] if r in CONSTANTS else constant(r, self.value()) for r in sorted(registers - {'dpl', 'dph'})] + dptr

    def show(self):
        rng = self.rng
        missing = rng.choice([0, 0, .3])
        flags = lambda: rng.random() >= missing
        out = [f'---\nname:            {self.name}\ntracksRegLiveness: true']
        if self.slots:
            out += ['frameInfo:', '  adjustsStack: true', '  hasCalls: true', 'stack:']
            out += [f'  - {{ id: {n}, size: {size}, alignment: 1 }}' for n, size in enumerate(self.slots)]
        out.append('body:             |')
        for n, (b, rows) in enumerate(zip(self.blocks, self.after)):
            out.append(f'  bb.{n}' + f' (call-frame-size {b.within})' * bool(b.within) + ':')
            out.append('    successors: ' + ', '.join(f'%bb.{s}' for s in b.successors))
            live = sorted(self.start[n] - RESERVED - {'sp'}, key=lambda r: list(DIRECT).index(r))
            if live:
                out.append('    liveins: ' + ', '.join('$' + r for r in live))
            out += ['    ' + i.show(live, flags) for i, live in zip(b.code + b.end, rows)]
            out.append('')
        return '\n'.join(out[:-1]) + '\n...\n'


CONSTANTS = {'b': Ins('MOV_B_IMM 7, {ID b}'), 'c': Ins('CLR_C {ID c}')}
EARLY_SHAPES = (['anything'] * 6 + ['call', 'call', 'sign_fill', 'step_register', 'copies', 'constants', 'xdata', 'number', 'internal', 'pointer']
                + ['spill'] * 10 + ['local', 'local', 'moves', 'moves', 'moves', 'arguments', 'arguments'])
SHAPES = ['anything'] * 8 + ['call', 'delayed_add', 'delayed_add', 'sign_mask', 'sign_fill', 'masked_add',
          'round_trip', 'round_trip', 'round_trip', 'step_register', 'step_register', 'copies', 'constant_through_register',
          'constants', 'constants', 'neutral', 'xdata', 'xdata', 'number', 'dptr_bytes', 'internal', 'internal', 'pointer', 'pointer',
          'stack_address', 'stack_address', 'stack_address', 'push', 'status']


class Module:
    def __init__(self, seed, count=20):
        rng = random.Random(f'mir {seed}')
        self.calls, self.vectors = [], 0
        self.early = rng.random() < .3
        self.functions = []
        for n in range(count):
            self.functions.append(Function(rng, f'f{n}', self))
        self.text = self.show()

    def call(self, rng, registers, pushed=0, reads=None):
        masked = rng.random() < .3
        if reads is None:
            reads = rng.sample(registers, rng.randint(0, 2)) + ['a'] * (rng.random() < .3) + ['c'] * (rng.random() < .1)
            if masked:
                reads += [r for r in ['dpl', 'dptr', 'b', 'r4'] if r not in reads and rng.random() < .3]
        self.calls.append(f'g{len(self.calls)}' + f'_{pushed}' * bool(pushed))
        return Call(self.calls[-1], reads, masked)

    def show(self):
        ir = [f'@{name} = addrspace({space}) global [{size} x i8] zeroinitializer' for name, (space, size) in MEMORY.items()]
        handlers = [f for f in self.functions if f.interrupt]
        ir += [f'define {"x86_stdcallcc " * f.sdcc}void @{f.name}({"i8 %x" * f.sdcc}){f" #{handlers.index(f)}" if f.interrupt else ""}'
               ' { ret void }' for f in self.functions]
        # These end below 0x80 together with the others, where direct addresses do.
        ir += [f'@{name} = addrspace(1) global [{size} x i8] zeroinitializer' for name, size in [('s', 20), ('t', 10)] * self.early]
        ir += ['@port = external addrspace(7) global i8']
        ir += [f'declare void @{name}()' for name in self.calls]
        ir += [f'attributes #{n} = {{ "interrupt"="{n}" }}' for n in range(len(handlers))]
        return '\n'.join(['--- |', *('  ' + l for l in ir), '...', *(f.show() for f in self.functions)])


def is_early(text):
    """Whether the passes start right behind register allocation."""
    return PLAIN in text


def callees(text):
    """An address for each function that the file calls."""
    return {name: 0xf000 + 4 * n for n, name in enumerate(re.findall(r'(?m)^  declare void @(\w+)', text))}


def compare(text, before, after, states=4):
    """How the functions of the file behave in two builds. Yields the name of each that differs, and how. A build is its
    code from address 0 on and its symbols. Raises Undefined if a function is not valid."""
    calls, early, sdcc = {}, is_early(text), re.findall(r'define x86_stdcallcc void @(\w+)', text)
    for name, operands in re.findall(r'LCALL @(g\w+), (.*)', text):
        used = re.findall(r'(implicit(?:-def)?) (dead |killed )?\$(\w+)', operands)
        calls[callees(text)[name]] = ([DIRECT[p] for k, _, r in used if k == 'implicit' and r != 'sp' for p in parts(r)],
                                      {DIRECT[p] for k, f, r in used if k != 'implicit' and f != 'dead ' and r != 'sp' for p in parts(r)},
                                      [DIRECT[r] for r in SCRATCH + MASKED * (MASK in operands)],
                                      int(name.partition('_')[2] or 0))
    for name, body in re.findall(r'(?ms)^name: +(\w+)$(.*?)^\.\.\.$', text):
        # What the second build has to give back: an interrupt handler everything, other functions what they save.
        kept = list(DIRECT) if 'RETI' in body else KEPT[name in sdcc] if early else []
        returned = re.search(r'RET_NOA(.*)', body)
        outputs = [DIRECT[p] for r in re.findall(r'\$(\w+)', returned[1]) for p in parts(r)] if returned else []
        for state in range(states):
            # A handler has the same frame addresses in both builds if it starts below what it saves.
            saved = pushes(*after, name) - pushes(*before, name)

            def runs(limit):
                return [run(code, symbols, name, calls, outputs, state, *more, limit)
                        for (code, symbols), *more in ((before, [], saved), (after, kept, 0))]
            seen = runs(3000)
            if any(isinstance(end, Endless) for _, end in seen) and not all(isinstance(end, Endless) for _, end in seen):
                seen = runs(12000)      # one was only faster
            if isinstance(seen[0][1], Undefined):
                raise seen[0][1]
            if how := difference(*seen, early):
                yield name, how
                break


def pushes(code, symbols, name):
    at = start = symbols[name] & 0xffff
    while code[at] == 0xc0:
        at += 2
    return (at - start) // 2


def run(code, symbols, name, calls, outputs, state, kept, up, limit):
    """The events of a run and its end: the outputs and variables, or an exception."""
    places = {v: symbols[v] & 0xffff for v in MEMORY}
    volatile = {a if space == 4 else -a for v, (space, size) in MEMORY.items() if v.endswith('v')
                for a in range(places[v], places[v] + size)}
    cpu = Cpu(code, [noise(state, 'iram', n) for n in range(256)], [noise(state, 'xdata', n) for n in range(256)] * 2, volatile,
              calls, state)
    cpu.memory = lambda: b''.join((cpu.xdata if MEMORY[v][0] == 4 else cpu.iram)[places[v]:places[v] + MEMORY[v][1]]
                                  for v in MEMORY)
    for r in ('a', 'b', 'dpl', 'dph'):
        cpu.sfr[DIRECT[r]] = noise(state, r)
    cpu.carry = noise(state, 'c') & 1
    value = lambda r: cpu.carry if r == 'c' else cpu.sfr[DIRECT[r]] if DIRECT[r] >= 0x80 else cpu.iram[DIRECT[r]]
    start = [value(r) for r in kept]
    try:
        cpu.run(symbols[name] & 0xffff, (symbols['__stack_start'] & 0xff) - 1 + up, limit)
        end = [cpu.get_carry() if d == 'c' else cpu.get(d) for d in outputs], cpu.memory()
        if lost := [r for r, x in zip(kept, start) if value(r) != x]:
            end = Undefined('changes ' + ' '.join(lost))
    except (Undefined, Endless) as e:
        end = e
    return cpu.events, end


def difference(before, after, early):
    (events, end), (new_events, new_end) = before, after
    for n, (x, y) in enumerate(zip(events, new_events)):
        # The passes of LLVM move accesses that are not volatile past volatile ones.
        if x != y and (x[:-1] != y[:-1] or not early or x[0] == 'call'):
            return f'event {n}: {show(x)}, then {show(y)}' + ' with other memory' * (x[:-1] == y[:-1])
    if isinstance(end, Endless) and isinstance(new_end, Endless):
        return ''
    if isinstance(new_end, Undefined):
        return str(new_end)
    if len(events) != len(new_events) or isinstance(end, Endless) != isinstance(new_end, Endless):
        return f'{len(events)} events, then {len(new_events)}'
    return '' if end == new_end else f'ends with {end[0]} and {end[1].hex()}, then {new_end[0]} and {new_end[1].hex()}'


def show(event):
    return ' '.join(f'0x{x:02x}' if isinstance(x, int) else x for x in event[:-1])


if __name__ == '__main__':
    print(Module(int(sys.argv[1]), *map(int, sys.argv[2:3])).text, end='')
