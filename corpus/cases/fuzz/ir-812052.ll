; XFAIL: => 00
; fails: rejected: ran out of registers during register allocation in function NAME
; cause: the constant 0 is in a virtual register of the class that has only A. Its second use is after calls, where A
; holds another value, so it cannot be reloaded there.
target triple = "mcs51"

define void @put(i8 %v) {
  store i8 0, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4)), align 1
  ret void
}

; Function Attrs: nocallback nocreateundeforpoison nofree nosync nounwind speculatable willreturn memory(none)
declare { i16, i1 } @llvm.smul.with.overflow.i16(i16, i16) #0

; Function Attrs: nocallback nofree nosync nounwind speculatable willreturn memory(none)
declare i32 @llvm.sshl.sat.i32(i32, i32) #1

define void @run_tests() {
entry:
  %v1 = load i16, ptr addrspace(4) inttoptr (i16 32006 to ptr addrspace(4)), align 1
  %v2 = call { i16, i1 } @llvm.smul.with.overflow.i16(i16 %v1, i16 %v1)
  %v4 = extractvalue { i16, i1 } %v2, 1
  %v5 = sext i1 %v4 to i32
  %v6 = call i32 @llvm.sshl.sat.i32(i32 %v5, i32 16)
  %v24 = trunc i32 %v6 to i8
  call void @put(i8 %v24)
  %v33 = sext i1 %v4 to i8
  call void @put(i8 %v33)
  ret void
}

attributes #0 = { nocallback nocreateundeforpoison nofree nosync nounwind speculatable willreturn memory(none) }
attributes #1 = { nocallback nofree nosync nounwind speculatable willreturn memory(none) }
