; RUN: => 08 00
; The addition behind a call moves in front of it. Its sum is still read from the accumulator behind the call.
target triple = "mcs51"
@x = internal addrspace(4) global i8 5
@calls = internal addrspace(4) global i8 4
define internal i8 @opaque() noinline {
  %c = load volatile i8, ptr addrspace(4) @calls
  %n = xor i8 %c, 1
  store volatile i8 %n, ptr addrspace(4) @calls
  ret i8 %n
}
define void @run_tests() {
  %x = load volatile i8, ptr addrspace(4) @x
  %c = call i8 @opaque()
  store volatile i8 %c, ptr addrspace(4) inttoptr (i16 32256 to ptr addrspace(4))
  %sum = add i8 %x, 3
  %low = and i8 %sum, 3
  store volatile i8 %low, ptr addrspace(4) inttoptr (i16 31745 to ptr addrspace(4))
  %d = call i8 @opaque()
  store volatile i8 %d, ptr addrspace(4) inttoptr (i16 32256 to ptr addrspace(4))
  store volatile i8 %sum, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4))
  ret void
}
