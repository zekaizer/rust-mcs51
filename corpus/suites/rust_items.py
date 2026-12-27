"""Finds the item of a Rust source file that a line belongs to, well enough to blank it out.

No parser: strings, characters and comments are masked, then braces are matched. A function is found inside a macro as
well, where most tests of the integer types are.
"""
import functools
import re

MASK = re.compile(r'''//[^\n]*|/\*.*?\*/|(?:br|r)(#*)".*?"\1|b?"(?:\\.|[^"\\])*"|b?'(?:\\(?:x..|u\{[^}]*\}|.)|[^\\'\n])\'''',
                  re.S)
OPEN, CLOSE = '([{', ')]}'


@functools.cache
def mask(text):
    return MASK.sub(lambda m: re.sub(r'[^\n]', ' ', m[0]), text)


def closing(text, i):
    """Index of the bracket that closes the one at i."""
    depth = 0
    for m in re.compile(r'[(\[{}\])]').finditer(text, i):
        depth += 1 if m[0] in OPEN else -1
        if depth == 0:
            return m.start()
    raise ValueError('unbalanced brackets')


def with_attributes(text, i):
    """Start of the attributes, qualifiers and visibility in front of the item keyword at i."""
    start = i
    while m := re.search(r'(?:#\s*\[[^\n]*\]|\$\(\s*#\[\$\w+\]\s*\)\*|\bpub(?:\([^)]*\))?|\bconst|\bunsafe|\basync|\bextern)\s*$',
                         text[:start]):
        start = m.start()
    return start


@functools.cache
def functions(text):
    """(start, end, name) of every function with a body, outer ones first."""
    found = []
    for m in re.finditer(r'\bfn\s+(\$?\w+)', text):
        body = re.compile(r'[{;]').search(text, m.end())
        # `;` in an array type of the signature is not the end of it
        while body and body[0] == ';' and text.count('[', m.end(), body.start()) > text.count(']', m.end(), body.start()):
            body = re.compile(r'[{;]').search(text, body.end())
        if body and body[0] == '{':
            found.append((with_attributes(text, m.start()), closing(text, body.start()) + 1, m[1]))
    return found


def items(text, start, end):
    """(start, end) of the items one after the other in text[start:end], with their attributes."""
    i = start
    while m := re.compile(r'[^\s;,]').search(text, i, end):
        first = i = m.start()
        while i < end:
            if text[i] in OPEN:
                close = closing(text, i)
                if text[i] == '{' and not re.match(r'(?:#\[[^\n]*\]\s*)*(?:pub\S*\s+)?(?:use|const|static|type)\b(?!\s+fn)',
                                                   text[first:i]):
                    i = close
                    break
                i = close
            elif text[i] == ';':
                break
            i += 1
        i = min(i + 1, end)
        yield first, i


def innermost(text, start, end, first, last):
    """The item in text[start:end] that touches first..last; modules and rules of macros are entered."""
    for a, b in items(text, start, end):
        if a < last and first < b:
            head = re.match(r'(?:#\[[^\n]*\]\s*)*(?:pub\S*\s+)?mod\s+\S+\s*\{|macro_rules!\s*\w+\s*\{|\(', text[a:b])
            if head and head[0] == '(':     # (pattern) => { body }
                body = re.compile(r'\s*=>\s*\{').match(text, closing(text, a) + 1)
                inside = body and body.end()
            else:
                inside = head and a + head.end()
            return inside and innermost(text, inside, closing(text, inside - 1), first, last) or (a, b)
    return None


@functools.cache
def item_at(text, line):
    """(start, end, name) of what must go so that the error in `line` (from 1) goes: the outermost function around it,
    or else the item, or the line when it holds a comment only."""
    masked = mask(text)
    offsets = [0] + [m.end() for m in re.finditer('\n', masked)]
    first = offsets[line - 1]
    last = offsets[line] - 1 if line < len(offsets) else len(masked)
    if masked[first:last].strip():
        first += len(masked[first:last]) - len(masked[first:last].lstrip())
    for start, end, name in functions(masked):
        if start < last and first < end:
            return start, end, name
    start, end = innermost(masked, 0, len(masked), first, last) or (first, last)
    word = re.search(r'\b(?:use|const|static|type|struct|enum|union|impl|mod|trait|macro_rules!)\s*[\w:<>]*|\w+!',
                     masked[start:end])
    return start, end, re.sub(r'\s+', '_', word[0]) if word else 'item'


def in_macro(text, line):
    """Whether a line belongs to the rules of a macro and to no function in them."""
    masked = mask(text)
    at = [0, *(m.end() for m in re.finditer('\n', masked))][line - 1]
    return (any(m.start() <= at < closing(masked, m.end() - 1) for m in re.finditer(r'macro_rules!\s*\w+\s*\{', masked))
            and not any(start <= at < end for start, end, _ in functions(masked)))


def blank(text, start, end):
    """The text without an item. Lines keep their numbers. The documentation goes as well: it needs its item."""
    while m := re.search(r'(?:^|\n)[ \t]*///[^\n]*\n\s*$', text[:start]):
        start = m.start() + (text[m.start()] == '\n')
    return text[:start] + re.sub(r'[^\n]', ' ', text[start:end]) + text[end:]
