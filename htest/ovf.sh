#!/bin/bash
# usage: ovf.sh MODE ARG_LO ARG_HI -> where the program stops
LLVM=${LLVM:-/usr/lib/llvm-22}
cd "$(dirname "$0")"; W=w/ovf; mkdir -p $W; cd $W
CF="-mmcs51 --model-large --std-c11"
$LLVM/bin/clang --target=msp430-none-elf -Oz -ffreestanding -S -emit-llvm ../../ovf.c -o t.ll
../../../target/debug/t51 t.ll > t.asm && sdas8051 -plosgff t.asm
cat > m.c <<EOC
#include <stdint.h>
void rs_init(void); void run_tests(void);
void halt(void) { while (1) ; }
void main(void) { volatile __xdata uint8_t *in = (volatile __xdata uint8_t *)0x7D00;
  in[0] = $1; in[1] = $2; in[2] = $3; rs_init(); run_tests(); halt(); }
EOC
sdcc $CF -c m.c -o m.rel >/dev/null && sdcc $CF m.rel t.rel -o t.ihx >/dev/null
addr() { grep -E " $1\b" t.map | awk '{print $2}' | tail -c 5; }
out=$(printf "break 0x%s\nbreak 0x%s\nbreak 0x%s\nrun\ndump xram 0x7c00 0x7c01\nquit\n" $(addr _halt) $(addr __t51_trap_sstk) $(addr __t51_trap_hwstk) | timeout 120 s51 -t 8052 t.ihx 2>&1)
pc=$(echo "$out" | grep -oE "Stop at 0x[0-9a-f]+" | head -1 | cut -c11-)
for l in _halt __t51_trap_sstk __t51_trap_hwstk; do [ "$(printf '%06x' 0x$(addr $l))" == "$pc" ] && echo "stopped at $l  OUT=$(echo "$out" | grep '^0x7c00' | cut -c29-34)"; done
