; RUN: => 00 01 02 03
; RUN -O0: => 00 01 02 03
; A local with initial values that no pass has cleaned up, as in a debug build. The copy was dropped, and the constant was
; read from the wrong memory.
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
@init = private constant [4 x i8] c"\00\01\02\03"
declare void @llvm.memcpy.p0.p0.i16(ptr, ptr, i16, i1)
define void @run_tests() {
  %a = alloca [4 x i8]
  call void @llvm.memcpy.p0.p0.i16(ptr %a, ptr @init, i16 4, i1 false)
  br label %loop
loop:
  %k = phi i16 [ 0, %0 ], [ %n, %loop ]
  %p = getelementptr i8, ptr %a, i16 %k
  %v = load i8, ptr %p
  %o = getelementptr i8, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4)), i16 %k
  store volatile i8 %v, ptr addrspace(4) %o
  %n = add i16 %k, 1
  %c = icmp eq i16 %n, 4
  br i1 %c, label %end, label %loop
end:
  ret void
}
