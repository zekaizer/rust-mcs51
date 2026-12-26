; RUN: => 09 01 02 09 02 00 03 00 01 05 03 04
; The other intrinsics with a mask: expandload and compressstore take the next byte of memory for each element that is set,
; llvm.vp.load takes a length besides the mask. A gather can have the addresses of constants as one constant vector.
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
@text = internal constant [4 x i8] c"\01\02\03\04"
@index = internal global i16 0
@mask = internal global i8 6
@buffer = internal global [2 x i8] zeroinitializer
declare <4 x i8> @llvm.masked.expandload.v4i8.p0(ptr, <4 x i1>, <4 x i8>)
declare void @llvm.masked.compressstore.v4i8.p0(<4 x i8>, ptr, <4 x i1>)
declare <2 x i8> @llvm.vp.load.v2i8.p0(ptr, <2 x i1>, i32)
define void @run_tests() {
  %i = load volatile i16, ptr @index
  %m = load volatile i8, ptr @mask
  %mask = bitcast i8 %m to <8 x i1>
  %four = shufflevector <8 x i1> %mask, <8 x i1> poison, <4 x i32> <i32 0, i32 1, i32 2, i32 3>
  %p = getelementptr i8, ptr @text, i16 %i
  %a = call <4 x i8> @llvm.masked.expandload.v4i8.p0(ptr %p, <4 x i1> %four, <4 x i8> splat (i8 9))
  store <4 x i8> %a, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4))
  %q = getelementptr i8, ptr @buffer, i16 %i
  call void @llvm.masked.compressstore.v4i8.p0(<4 x i8> <i8 1, i8 2, i8 3, i8 4>, ptr %q, <4 x i1> %four)
  %b0 = load volatile i8, ptr @buffer
  %b1 = load volatile i8, ptr getelementptr (i8, ptr @buffer, i16 1)
  store volatile i8 %b0, ptr addrspace(4) inttoptr (i16 31748 to ptr addrspace(4))
  store volatile i8 0, ptr addrspace(4) inttoptr (i16 31749 to ptr addrspace(4))
  store volatile i8 %b1, ptr addrspace(4) inttoptr (i16 31750 to ptr addrspace(4))
  store volatile i8 0, ptr addrspace(4) inttoptr (i16 31751 to ptr addrspace(4))
  %length = trunc i16 %i to i8
  %n = add i8 %length, 1
  %long = zext i8 %n to i32
  %c = call <2 x i8> @llvm.vp.load.v2i8.p0(ptr %p, <2 x i1> splat (i1 true), i32 %long)
  %c0 = extractelement <2 x i8> %c, i32 0
  store volatile i8 %c0, ptr addrspace(4) inttoptr (i16 31752 to ptr addrspace(4))
  store volatile i8 5, ptr addrspace(4) inttoptr (i16 31753 to ptr addrspace(4))
  %one = xor i16 %i, 1
  %e = insertelement <2 x ptr> <ptr getelementptr (i8, ptr @text, i16 2), ptr @text>, ptr getelementptr (i8, ptr @text, i16 3), i16 %one
  %e0 = extractelement <2 x ptr> %e, i16 %i
  %e1 = extractelement <2 x ptr> %e, i16 %one
  %d0 = load i8, ptr %e0
  %d1 = load i8, ptr %e1
  store volatile i8 %d0, ptr addrspace(4) inttoptr (i16 31754 to ptr addrspace(4))
  store volatile i8 %d1, ptr addrspace(4) inttoptr (i16 31755 to ptr addrspace(4))
  ret void
}
