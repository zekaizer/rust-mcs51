; One instruction reads or writes a byte, and only the compiler can reorder accesses. So a fence is no code.
; RUN: => 7f 05 09
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
@flag = internal addrspace(4) global i8 5

define void @run_tests() {
  %in = load atomic i8, ptr addrspace(4) inttoptr (i16 32000 to ptr addrspace(4)) acquire, align 1
  store atomic i8 %in, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4)) release, align 1
  store atomic i8 5, ptr addrspace(4) @flag monotonic, align 1
  fence seq_cst
  %old = load atomic i8, ptr addrspace(4) @flag seq_cst, align 1
  store i8 9, ptr addrspace(4) @flag
  fence syncscope("singlethread") acq_rel
  %new = load i8, ptr addrspace(4) @flag
  store volatile i8 %old, ptr addrspace(4) inttoptr (i16 31745 to ptr addrspace(4))
  store volatile i8 %new, ptr addrspace(4) inttoptr (i16 31746 to ptr addrspace(4))
  ret void
}
