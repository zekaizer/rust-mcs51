#!/bin/sh
# Hook shim check: caller in register bank 1 with live A/B/DPTR/R2-R7/C,
# t51 DATA placed at 0x30 (must not overlap the caller's bank or vendor DATA).
set -e
cd "$(dirname "$0")"
../target/debug/t51 -hook=rs_hook ../build.ll > rs51.asm   # build.ll from ../run.sh
head -2 rs51.asm
sdas8051 -plosgff rs51.asm
CF="-mmcs51 --model-large --std-c11"
sdcc $CF -c hmain.c -o hmain.rel
sdcc $CF --data-loc 0x30 hmain.rel rs51.rel -o h.ihx
H=$(grep -E " _halt\b" h.map | awk '{print $2}' | tail -c 5)
printf "break 0x%s\nrun\ndump xram 0x7c00 0x7c08\ndump xram 0x7e00 0x7e0c\nquit\n" "$H" | s51 -t 8052 h.ihx | grep -E "^0x7[ce]"
echo "expect 7c00: 05 ef a2 a1 af c3 8b 98 08"
echo "expect 7e00: B=5b r2-r7=22..77 dph=12 dpl=34 psw=88 a=a5 sp_after=sp_before"
