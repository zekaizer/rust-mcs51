#!/bin/bash
# exit 0 when demoted and non-demoted t51 builds of $1 disagree
f=$1; d=$(mktemp -d); cd $d
CF="-mmcs51 --model-large --std-c11"
sim() { local h=$(grep -E " _halt\b" $1.map | awk '{print $2}'); printf "break 0x${h: -4}\nrun\ndump xram 0x7c00 0x7c2f\nquit\n" | timeout 10 s51 -t 8052 $1.ihx 2>&1 | grep -E "^0x7c" | cut -c 29-51 | tr -s ' \n' ' '; }
ok=1
for v in a b; do
  lim=1000; [ $v = b ] && lim=${LIMIT:-30}
  $(dirname $0)/../target/debug/t51 -data-limit=$lim $f > $v.asm 2>/dev/null || { ok=0; break; }
  sdas8051 -plosgff $v.asm >/dev/null 2>&1 || { ok=0; break; }
  sdcc $CF $(dirname $0)/m.rel $v.rel -o $v.ihx >/dev/null 2>&1 || { ok=0; break; }
done
[ $ok = 1 ] && A=$(sim a) && B=$(sim b)
cd /; rm -rf $d
[ $ok = 1 ] && [ -n "$A" ] && [ "$A" != "$B" ]
