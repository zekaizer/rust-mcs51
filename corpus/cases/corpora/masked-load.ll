; XFAIL: => 01 09 03 04
; Wrong code. llvm.masked.load, as core::simd makes it, reads through a plain pointer, but the memory model does not know
; it as an access: it reads XDATA, although the pointer means a constant in CODE. A constant index would be folded away.
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
@text = internal constant [4 x i8] c"\01\02\03\04"
@index = internal global i16 0
declare <4 x i8> @llvm.masked.load.v4i8.p0(ptr, <4 x i1>, <4 x i8>)
define void @run_tests() {
  %i = load volatile i16, ptr @index
  %p = getelementptr i8, ptr @text, i16 %i
  %v = call <4 x i8> @llvm.masked.load.v4i8.p0(ptr align 1 %p, <4 x i1> <i1 1, i1 0, i1 1, i1 1>, <4 x i8> splat (i8 9))
  store <4 x i8> %v, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4))
  ret void
}
