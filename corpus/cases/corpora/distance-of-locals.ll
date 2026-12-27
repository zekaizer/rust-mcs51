; RUN: => 06 00
; The distance of two locals. Locals are places in one global, and DAGCombiner made a constant of the difference of two
; addresses in it, as an unsigned number of 64 bits: an assertion in SelectionDAG when it was negative.
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
declare i16 @llvm.smax.i16(i16, i16)
define void @run_tests() {
  %a = alloca [6 x i8]
  %b = alloca [6 x i8]
  %x = ptrtoint ptr %a to i16
  %y = ptrtoint ptr %b to i16
  %1 = sub i16 %x, %y
  %2 = sub i16 %y, %x
  %3 = call i16 @llvm.smax.i16(i16 %1, i16 %2)
  store volatile i16 %3, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4))
  ret void
}
