; RUN: => 07 09 07 09
; The address of a function goes to two places with a call in between. With 8 virtual registers the address is loaded
; again behind the call, when DPTR already points to the second place.
target triple = "mcs51"

@OUT = external addrspace(4) global i8
@slots = internal global [2 x ptr] zeroinitializer
@at = internal global i16 0

define internal void @put(i8 %v) noinline nounwind {
  %n = load volatile i16, ptr @at
  %p = getelementptr i8, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4)), i16 %n
  store volatile i8 %v, ptr addrspace(4) %p
  %m = add i16 %n, 1
  store volatile i16 %m, ptr @at
  ret void
}

define internal i8 @seven() noinline nounwind {
  ret i8 7
}

define internal void @fill(ptr %p, ptr %q) noinline nounwind {
  store volatile ptr @seven, ptr %p
  call void @again()
  store volatile ptr @seven, ptr %q
  ret void
}

define internal void @again() noinline nounwind {
  call void asm sideeffect "", ""()
  ret void
}

define void @run_tests() nounwind {
  store volatile ptr null, ptr getelementptr ([2 x ptr], ptr @slots, i16 0, i16 1)
  call void @fill(ptr @slots, ptr getelementptr ([2 x ptr], ptr @slots, i16 0, i16 1))
  %f = load volatile ptr, ptr @slots
  %x = call i8 %f()
  call void @put(i8 %x)
  %g = load volatile ptr, ptr getelementptr ([2 x ptr], ptr @slots, i16 0, i16 1)
  %same = icmp eq ptr %g, %f
  %y = select i1 %same, i8 9, i8 0
  call void @put(i8 %y)
  ret void
}
