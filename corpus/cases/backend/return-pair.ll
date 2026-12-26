; RUN: => 01 7f
; Option<u8> as rustc returns it. Expected OUT[0..1] = 01 7f; the callee writes the pair to XDATA, the caller reads IDATA.
target triple = "mcs51"
define internal { i1, i8 } @pop() noinline {
  %v = load volatile i8, ptr inttoptr (i16 32000 to ptr)
  %a = insertvalue { i1, i8 } { i1 true, i8 undef }, i8 %v, 1
  ret { i1, i8 } %a
}
define void @run_tests() {
  %r = call { i1, i8 } @pop()
  %t = extractvalue { i1, i8 } %r, 0
  %v = extractvalue { i1, i8 } %r, 1
  %z = zext i1 %t to i8
  store volatile i8 %z, ptr inttoptr (i16 31744 to ptr)
  store volatile i8 %v, ptr inttoptr (i16 31745 to ptr)
  ret void
}
