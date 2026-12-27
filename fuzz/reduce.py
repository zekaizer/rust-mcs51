"""Makes a failing Rust or C program smaller, by its text.

`reduce(text, fails, pool)` returns a text that is as small as this finds and for which `fails` still holds. `fails` has
to reject texts that do not compile. Works on programs with one statement per line, as gen.py and gen_rust.py write them.
"""
import re

TOKEN = re.compile(r"""//[^\n]*|"(?:\\.|[^"\\])*"|b?'(?:\\.|[^'\\])'|'\w+|\d[\w]*(?:\.\d\w*)?|[A-Za-z_]\w*|\.\.=|\.\.|::|->|=>
                       |<<=|>>=|&&|\|\||[-+*/%&|^!=<>]=|<<|>>|\S""", re.X)
OPEN, CLOSE = '([{', ')]}'
BINARY = {'+', '-', '*', '/', '%', '&', '|', '^', '&&', '||', '<<', '>>', '==', '!=', '<', '>', '<=', '>=', '?', ':', '..', '..='}
PREFIX = {'-', '!', '~', '*', '&', 'mut', 'move'}
STOP = {';', ',', '=>', '=', 'let', 'return', 'in', 'else', 'for', 'while', 'loop', 'fn', '->', 'break', 'impl', 'struct', 'enum'}


class Text:
    """Tokens of a text, with the partner of each bracket."""
    def __init__(self, text):
        self.text, self.rust = text, 'fn ' in text
        found = [m for m in TOKEN.finditer(text) if not m[0].startswith('//')]
        self.tok = [m[0] for m in found]
        self.pos = [m.span() for m in found]
        self.match, stack = {}, []
        for i, t in enumerate(self.tok):
            if t in OPEN:
                stack.append(i)
            elif t in CLOSE and stack:
                self.match[stack.pop()] = i

    def cut(self, a, b):
        """The text of the tokens a..b (b excluded)."""
        return self.text[self.pos[a][0]:self.pos[b - 1][1]] if a < b else ''

    def put(self, a, b, new):
        return self.text[:self.pos[a][0]] + new + self.text[self.pos[b - 1][1]:]

    def commas(self, a, b):
        """The parts of a..b between commas at the top level."""
        parts, i, start = [], a, a
        while i < b:
            if self.tok[i] == ',':
                parts.append((start, i))
                start = i + 1
            i = self.match.get(i, i) + 1
        return parts + [(start, b)] if start < b else parts

    def values(self, a, b):
        """The expressions in a..b: list elements, values of match arms and of `let`, the end of a block."""
        parts, i, start = [], a, a
        while i < b:
            if self.tok[i] in (',', ';', '=>', '='):
                if self.tok[i] in ',;':
                    parts.append((start, i))
                start = i + 1
            i = self.match.get(i, i) + 1
        return parts + [(start, b)] if start < b else parts

    def operand(self, i, end):
        """The end of the operand that starts at token i and the parts of it that could replace it."""
        t, parts = self.tok, []
        start = i
        while i < end and t[i] in PREFIX:
            i += 1
        if i > start and i < end:
            parts.append(i)
        if i >= end:
            return end, []
        inner = []
        if t[i] == 'if' or t[i] == 'match':
            while i < end and t[i] in ('if', 'match', 'else'):
                while i < end and t[i] != '{':
                    i = self.match.get(i, i) + 1
                if i >= end or i not in self.match:
                    return end, []
                inner += self.values(i + 1, self.match[i])
                i = self.match[i] + 1
            return i, inner
        if t[i] in ('|', '||'):     # a closure reaches to the end
            return end, []
        cast = t[i] == '(' and i in self.match and i + 1 < end and all(re.fullmatch(r'\w+|\*', x) for x in t[i + 1:self.match[i]]) \
            and self.match[i] + 1 < end and (re.match(r'[\w(~!-]', t[self.match[i] + 1]) and t[self.match[i] + 1] not in BINARY - {'-'})
        if cast:                    # C: (type)operand
            stop, _ = self.operand(self.match[i] + 1, end)
            return stop, [(self.match[i] + 1, stop)]
        ends = []
        while i < end:
            if t[i] in OPEN and i in self.match:
                inner += self.values(i + 1, self.match[i])
                i = self.match[i] + 1
            else:
                i += 1
            if i < end and t[i] == '::' and i + 1 < end and t[i + 1] == '<':
                while i < end and t[i] != '>':
                    i += 1
                i += 1
            if t[i - 1] in ('.', '::'):
                continue
            ends.append(i)
            if i < end and (t[i] in '([.' or t[i] == '::' or t[i] == '{' and re.fullmatch(r'[A-Z]\w*', t[i - 1])):
                continue
            if i < end and t[i] == '?' and (i + 1 == end or t[i + 1] in '.;,)'):
                continue
            if i + 1 < end and t[i] == 'as':
                i += 2
            if i < end and t[i] == '.':
                continue
            break
        casted = [(start, ends[-1])] if ends and ends[-1] < i else []
        return i, casted + [(start, e) for e in ends[:-1][::-1]] + inner

    def edits(self):
        """Smaller texts, by removing or replacing one expression or list element."""
        out, t = [], self.tok
        seen = set()

        def replace(a, b, new):
            old = self.cut(a, b)
            if len(new) < len(old) or old not in ('0', '1') and new in ('0', '1') and re.fullmatch(r'\w+', old) and not old.isdigit():
                e = self.put(a, b, new)
                if e not in seen:
                    seen.add(e)
                    out.append((self.pos[b - 1][1] - self.pos[a][0] - len(new), e))

        i = 0
        while i < len(t):
            if t[i] in OPEN and i in self.match:
                parts = self.commas(i + 1, self.match[i])
                for k, (a, b) in enumerate(parts):
                    if len(parts) > 1:
                        replace(a, b + 1 if k + 1 < len(parts) else b, '')
            i += 1
        for i in range(len(t)):
            before = t[i - 1] if i else ';'
            if t[i] in STOP or t[i] in CLOSE or before in ('.', '::', 'fn', 'as', 'let', 'mut', "struct", 'enum', 'impl', '->'):
                continue
            if not (before in BINARY or before in OPEN or before in STOP or before in PREFIX or before in ('if', 'match', '|', '}')
                    or before == ')'):
                continue
            end, stack = i, 0
            while end < len(t) and t[end] not in CLOSE and t[end] not in STOP:
                end = self.match.get(end, end) + 1
            if end <= i:
                continue
            stop, parts = self.operand(i, end)
            if stop <= i:
                continue
            for p in parts:
                a, b = p if isinstance(p, tuple) else (p, stop)
                if a < b:
                    new = self.cut(a, b)
                    wrap = any(x in BINARY for x in t[a:b]) and not (t[a] in OPEN and self.match.get(a) == b - 1)
                    replace(i, stop, f'({new})' if wrap else new)
            for new in ('0', '1') + ('true', 'false') * self.rust:
                replace(i, stop, new)
            if stop < end and t[stop] in BINARY:        # a op b -> a, b
                replace(i, stop + 1, '')
                after, _ = self.operand(stop + 1, end)
                replace(stop, after, '')
        return [e for _, e in sorted(out, key=lambda x: -x[0])]


def units(lines):
    """For each line the end of the statement or item that starts there."""
    ends = []
    for i in range(len(lines)):
        depth, k = 0, i
        while k < len(lines):
            line = re.sub(r"b?'(?:\\.|[^'\\])'", '0', lines[k])
            low = 0
            for c in line:
                depth += (c in OPEN) - (c in CLOSE)
                low = min(low, depth)
            k += 1
            if low < 0:
                k = i
                break
            if depth <= 0:
                break
        ends.append(k)
    return ends


def line_edits(text):
    """Texts without some statements or items, large pieces first, and with a block in place of its statement."""
    lines = text.split('\n')
    ends = units(lines)
    out = []
    for i, e in enumerate(ends):
        if e <= i or not lines[i].strip():
            continue
        run = [e]
        while run[-1] < len(lines) and ends[run[-1]] > run[-1]:
            run.append(ends[run[-1]])
        for n in {len(run), len(run) // 2, len(run) // 4, 1}:
            if n:
                out.append((run[n - 1] - i, '\n'.join(lines[:i] + lines[run[n - 1]:])))
        if e - i > 2:
            body = [l[4:] if l.startswith('    ') else l for l in lines[i + 1:e - 1]]
            if not any(re.match(r'\} else', l) for l in body):
                out.append((2, '\n'.join(lines[:i] + body + lines[e:])))
            else:
                k = next(k for k, l in enumerate(body) if re.match(r'\} else', l))
                out += [(2, '\n'.join(lines[:i] + b + lines[e:])) for b in (body[:k], body[k + 1:])]
                out.append((2, '\n'.join(lines[:i + 1 + k] + [lines[e - 1]] + lines[e:])))
    return [t for _, t in sorted(out, key=lambda x: -x[0])]


def parameter_edits(text):
    """Texts where a function has a parameter less, in its definition and in every call."""
    t = Text(text)
    out = []
    for i, x in enumerate(t.tok):
        if not (t.tok[i + 1:i + 2] == ['('] and re.match(r'\w', x) and i and (t.tok[i - 1] == 'fn' or re.match(r'\w+$', t.tok[i - 1]))):
            continue
        n = len(t.commas(i + 2, t.match.get(i + 1, i + 2)))
        for k in range(n):
            cuts = []
            for j, y in enumerate(t.tok):
                if y == x and t.tok[j + 1:j + 2] == ['('] and j + 1 in t.match:
                    parts = t.commas(j + 2, t.match[j + 1])
                    if len(parts) == n:
                        a, b = parts[k]
                        last = k == n - 1
                        cuts.append((t.pos[a - (last and n > 1)][0], t.pos[b - last][1]))
            new = text
            for a, b in sorted(cuts, reverse=True):
                if any(a < c and d < b for c, d in cuts):
                    break
                new = new[:a] + new[b:]
            else:
                out.append(new)
    return out


def first(candidates, fails, pool, width):
    """The index of the first candidate that fails, or None."""
    for i in range(0, len(candidates), width):
        for k, bad in enumerate(pool.map(fails, candidates[i:i + width])):
            if bad:
                return i + k
    return None


def reduce(text, fails, pool, width=6, log=lambda s: None):
    tried = {text}
    while True:
        start = text
        for edits in (line_edits, parameter_edits, lambda x: Text(x).edits()):
            at, better = 0, False
            while True:
                fresh = [e for e in dict.fromkeys(edits(text)) if e not in tried]
                k = first(fresh[at:], fails, pool, width)
                if k is None:
                    tried.update(fresh[at:])
                    if not better and at == 0:
                        break
                    at, better = 0, False   # once more from the start: what was needed before may go now
                    continue
                tried.update(fresh[at:at + k + 1])
                text, at, better = fresh[at + k], at + k, True
                log(f'{len(text)} bytes')
        if text == start:
            return text
