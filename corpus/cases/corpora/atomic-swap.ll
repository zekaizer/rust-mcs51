; XFAIL: => 05 09
; The exchange of a byte with memory, as atomic_flag of C needs it. The backend cannot select it. For a word it says that
; the operation is not supported.
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
@flag = internal global i8 5
define void @run_tests() {
  store i8 5, ptr @flag
  %old = atomicrmw xchg ptr @flag, i8 9 seq_cst
  %new = load i8, ptr @flag
  store volatile i8 %old, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4))
  store volatile i8 %new, ptr addrspace(4) inttoptr (i16 31745 to ptr addrspace(4))
  ret void
}
