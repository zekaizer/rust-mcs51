; RUN: => 00
; Failed because a pair with a byte in it was returned in registers that the caller did not read.
target triple = "mcs51"

define { i8, i16 } @f0() {
entry:
  ret { i8, i16 } zeroinitializer
}

define void @run_tests() {
entry:
  %v26 = call { i8, i16 } @f0()
  %v28 = extractvalue { i8, i16 } %v26, 1
  %v33 = trunc i16 %v28 to i8
  store i8 %v33, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4)), align 1
  ret void
}
