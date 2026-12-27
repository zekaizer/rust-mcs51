; RUN: => 07 00 11 00 0b 00 05 00 07 00 11 00 0b 00 05 00
; A call through a pointer whose arguments fill the registers for words, one of them the address of a function. With 8
; virtual registers nothing is left for the address to call.
target triple = "mcs51"

@OUT = external addrspace(4) global i8
@target = internal global ptr @callee
@at = internal global i16 0

define internal void @put(i16 %v) noinline nounwind {
  %n = load volatile i16, ptr @at
  %p = getelementptr i8, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4)), i16 %n
  store volatile i16 %v, ptr addrspace(4) %p
  %m = add i16 %n, 2
  store volatile i16 %m, ptr @at
  ret void
}

define internal i16 @seven() noinline nounwind {
  ret i16 7
}

define internal void @callee(ptr %f, i16 %a, i16 %b, i16 %c) noinline nounwind {
  %x = call i16 %f()
  call void @put(i16 %x)
  call void @put(i16 %a)
  call void @put(i16 %b)
  call void @put(i16 %c)
  ret void
}

define void @run_tests() nounwind {
  store volatile i16 0, ptr @at
  %f = load volatile ptr, ptr @target
  call void %f(ptr @seven, i16 17, i16 11, i16 5)
  %g = load volatile ptr, ptr @target
  call void %g(ptr @seven, i16 17, i16 11, i16 5)
  ret void
}
