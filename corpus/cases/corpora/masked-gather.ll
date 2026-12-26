; XFAIL: => 04 02
; Wrong code. llvm.masked.gather has the same cause as masked-load.ll. Its pointers are the elements of a vector.
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
@text = internal constant [4 x i8] c"\01\02\03\04"
@index = internal global [2 x i16] [i16 3, i16 1]
declare <2 x i8> @llvm.masked.gather.v2i8.v2p0(<2 x ptr>, <2 x i1>, <2 x i8>)
define void @run_tests() {
  %i = load <2 x i16>, ptr @index
  %p = getelementptr i8, ptr @text, <2 x i16> %i
  %v = call <2 x i8> @llvm.masked.gather.v2i8.v2p0(<2 x ptr> align 1 %p, <2 x i1> splat (i1 true), <2 x i8> poison)
  store <2 x i8> %v, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4))
  ret void
}
