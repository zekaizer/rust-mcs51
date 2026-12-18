# generate saturating float->int conversions used by llvm.fpto[su]i.sat
print('#include <stdint.h>')
for src, ft in (('f32', 'float'), ('f64', 'double')):
    for w in (8, 16, 32, 64):
        for sg in ('s', 'u'):
            it = ('int%d_t' if sg == 's' else 'uint%d_t') % w
            lo = '0' if sg == 'u' else f'(-(({ft})((uint64_t)1 << {w - 1})))'
            hi = f'(({ft})((uint64_t)1 << {w - 1}))' if sg == 's' else f'(({ft})((uint64_t)1 << {w - 1}) * 2)'
            mx = f'INT{w}_MAX' if sg == 's' else f'UINT{w}_MAX'
            mn = f'INT{w}_MIN' if sg == 's' else '0'
            print(f'{it} __t51_fpto{sg}i_sat_i{w}_{src}({ft} x) {{')
            print(f'    if (x != x) return 0;')
            print(f'    if (x >= {hi}) return {mx};')
            print(f'    if (x {"<" if sg == "s" else "<="} {lo}) return {mn};')
            print(f'    return ({it})x;')
            print('}')
