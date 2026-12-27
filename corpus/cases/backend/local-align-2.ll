; A local with align 2 in the IR (as msp430 IR has). The backend puts it at any address but folds +1 to |1.
; RUN: => 7f
; Expected 34 7f 80 7f: the four bytes of a local [4 x i8] align 2, filled from IN[3..], after an odd-sized local.
target triple = "mcs51"
define internal i8 @f(i16 %i) noinline {
  %a = alloca [4 x i8], align 4
  %b = alloca [3 x i8], align 1
  br label %fill
fill:
  %j = phi i16 [ 0, %0 ], [ %j1, %fill ]
  %q = getelementptr i8, ptr addrspace(4) inttoptr (i16 32000 to ptr addrspace(4)), i16 %j
  %v = load volatile i8, ptr addrspace(4) %q
  %p = getelementptr i8, ptr %a, i16 %j
  store volatile i8 %v, ptr %p
  %j1 = add nuw i16 %j, 1
  %c = icmp ult i16 %j1, 4
  br i1 %c, label %fill, label %done
done:
  %b1 = getelementptr i8, ptr %b, i16 %i
  store volatile i8 5, ptr %b1
  %a1 = getelementptr i8, ptr %a, i16 1
  %x = load volatile i8, ptr %a1
  %a3 = getelementptr i8, ptr %a, i16 3
  %y = load volatile i8, ptr %a3
  %r = xor i8 %x, %y
  ret i8 %r
}
define void @run_tests() {
  %i = load volatile i8, ptr addrspace(4) inttoptr (i16 32002 to ptr addrspace(4))
  %k = and i8 %i, 1
  %z = zext i8 %k to i16
  %r = call i8 @f(i16 %z)
  store volatile i8 %r, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4))
  ret void
}
