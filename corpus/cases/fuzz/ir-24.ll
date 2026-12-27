; RUN: => 00
; Failed because SHL8 became blocks between the copies of the arguments to registers and the call, which were not live into them.
target triple = "mcs51"

define void @put(i8 %v) {
  store i8 0, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4)), align 1
  ret void
}

define { i32, i32 } @f1(i8 %v24, i128 %v26) {
entry:
  ret { i32, i32 } zeroinitializer
}

define void @run_tests() {
entry:
  %v48 = load i8, ptr addrspace(4) inttoptr (i16 32003 to ptr addrspace(4)), align 1
  %v56 = call { i32, i32 } @f1(i8 0, i128 0)
  %v49 = trunc i8 %v48 to i2
  %v59 = sext i2 %v49 to i5
  %v61 = shl i5 %v59, %v59
  %v62 = zext i5 %v61 to i8
  call void @put(i8 %v62)
  ret void
}
