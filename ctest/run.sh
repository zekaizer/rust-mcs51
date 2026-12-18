#!/bin/bash
# usage: run.sh N  -> prints status line for test N
LLVM=${LLVM:-/usr/lib/llvm-23}
N=$1; W=work/$N; rm -rf $W; mkdir -p $W; cd $W
CF="-mmcs51 --model-large --std-c11"
sim() { local h=$(grep -E " _halt\b" $1.map | awk '{print $2}'); printf "break 0x${h: -4}\nrun\ndump xram 0x7c00 0x7c2f\nquit\n" | timeout 20 s51 -t 8052 $1.ihx 2>&1 | grep -E "^0x7c" | cut -c 29-51 | tr -s ' \n' ' '; }
# B: SDCC reference
sdcc $CF -DTEST=$N -c ../../tests.c -o ref_t.rel >ref.log 2>&1 && sdcc $CF -c ../../main.c -o ref_m.rel >>ref.log 2>&1 && sdcc $CF ref_m.rel ref_t.rel -o ref.ihx >>ref.log 2>&1 || { echo "T$N REF-BUILD-FAIL"; exit; }
R=$(sim ref)
# A: clang -> IR -> t51
$LLVM/bin/clang --target=msp430-none-elf -Oz -ffreestanding -DTEST=$N -S -emit-llvm ../../tests.c -o t.ll 2>clang.log || { echo "T$N CLANG-FAIL"; exit; }
../../../target/debug/t51 t.ll > t.asm 2>t51.log || { echo "T$N T51-REJECT: $(head -c 150 t51.log)"; exit; }
sdas8051 -plosgff t.asm >as.log 2>&1 || { echo "T$N ASM-FAIL: $(head -3 as.log)"; exit; }
sdcc $CF -DT51 -c ../../main.c -o m.rel >/dev/null 2>&1; sdcc $CF m.rel t.rel -o t.ihx >ld.log 2>&1 || { echo "T$N LINK-FAIL: $(head -3 ld.log)"; exit; }
T=$(sim t)
sz() { grep -E "^A $2 " $1 | awk '{print $4}' | xargs -I{} printf "%d" 0x{}; }
st=$([ "$R" == "$T" ] && echo PASS || echo FAIL)
rom() { grep -E "ROM/EPROM/FLASH" $1.mem | awk '{print $4}'; }
printf "T%-2s %s  ROM t51=%sB sdcc=%sB  DATA t51=%sB\n" $N $st $(rom t) $(rom ref) $(sz t.rel DSEG)
[ $st == FAIL ] && { echo "   ref: $R"; echo "   t51: $T"; }
