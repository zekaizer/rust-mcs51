"""The tests of the LLVM fork for the 8051, run by llvm-lit: code generation, assembler and linker."""
import json

from run import BIN, BuildError, tool

CODES = {'PASS': 'pass', 'XFAIL': 'pass', 'UNSUPPORTED': 'n/a'}


class Lit:
    def __init__(self, source, recorded, ram):
        self.source = source    # the tests say themselves what a plain pointer means

    @staticmethod
    def group(name):
        """Tests with the same group are together in the sample or not."""
        return name

    def results(self, work, only):
        library = BIN.parent / 'lib/clang/23/mcs51/libmcs51builtins.a'
        for needed in (BIN / 'clang', BIN / 'llvm-lit', library):
            if not needed.exists():
                raise SystemExit(f'{needed} is missing: some of the tests need it')
        # the paths of the build folder: lld finds its tests through a file there
        lit = [BIN / 'llvm-lit', '-q', f'-j{self.jobs}', '-o', 'lit.json']
        found = {}
        for folder, extra in ((self.source / 'llvm/test/CodeGen/8051', []), (self.source / 'llvm/test/MC/MCS51', []),
                              (BIN.parent / 'tools/lld/test', ['--filter=mcs51-'])):
            try:
                tool([*lit, *extra, folder], work, timeout=600)
            except BuildError:
                if not (work / 'lit.json').exists():
                    raise
            for t in json.loads((work / 'lit.json').read_text())['tests']:
                name = t['name'].split(' :: ')[1]
                if t['code'] not in ('EXCLUDED', 'SKIPPED'):
                    found[name] = (CODES.get(t['code'], 'fail'), '')
            (work / 'lit.json').unlink()
        return found

    def discover(self, work, pool, only):
        self.jobs = pool._max_workers
        return self.results(work, only)

    def run(self, work, pool, names):
        self.jobs = pool._max_workers
        # all of them take a few seconds
        found = self.results(work, None)
        return {n: found.get(n, ('n/a', 'is gone')) for n in names}


SUITES = {'llvm-lit': Lit}
