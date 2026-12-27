; RUN: => 5a 02
; An address whose halves are the same computed byte: 0x2121 in XDATA, and 0 in CODE, where the jump to the startup code is.
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"

define void @run_tests() {
  store volatile i8 90, ptr addrspace(4) inttoptr (i16 8481 to ptr addrspace(4))
  %x = call i8 @xdata(i8 53, i8 20)
  store volatile i8 %x, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4))
  %c = call i8 @code(i8 53, i8 53)
  store volatile i8 %c, ptr addrspace(4) inttoptr (i16 31745 to ptr addrspace(4))
  ret void
}

define internal i8 @xdata(i8 %a, i8 %b) noinline {
  %x = xor i8 %a, %b
  %low = zext i8 %x to i16
  %high = shl nuw i16 %low, 8
  %address = or disjoint i16 %high, %low
  %p = inttoptr i16 %address to ptr addrspace(4)
  %v = load volatile i8, ptr addrspace(4) %p
  ret i8 %v
}

define internal i8 @code(i8 %a, i8 %b) noinline {
  %x = xor i8 %a, %b
  %low = zext i8 %x to i16
  %high = shl nuw i16 %low, 8
  %address = or disjoint i16 %high, %low
  %p = inttoptr i16 %address to ptr addrspace(5)
  %v = load volatile i8, ptr addrspace(5) %p
  ret i8 %v
}
