; RUN: => 7f 80 ff ff 00 80 01 00 7f 80 ff ff 00 80 01 00 1c 80 ff ff 00 1c 80 ff ff 00
; Calls through every kind of signature: values from the input go through functions, directly and by address, as
; arguments in registers and on the stack and as parts of results. Generated; expected bytes from the generator.
target triple = "mcs51"
@sink = internal global i8 0
define internal void @noise(i8 %x) noinline {
  store volatile i8 %x, ptr @sink
  ret void
}
define internal double @f0(i64 %a0, i40 %a1, i32 %a2, i32 %a3, i16 %a4) noinline {
  %l1 = load volatile double, ptr addrspace(4) inttoptr (i16 32000 to ptr addrspace(4))
  ret double %l1
}
@p0 = internal global ptr @f0
define internal { i8, i32 } @f1(double %a0) noinline {
  %loc = alloca [6 x i8], align 1, addrspace(2)
  store volatile i8 7, ptr addrspace(2) %loc
  %l1 = load volatile i32, ptr addrspace(4) inttoptr (i16 32001 to ptr addrspace(4))
  call void @noise(i8 3)
  %l2 = insertvalue { i8, i32 } undef, i8 28, 0
  %l3 = insertvalue { i8, i32 } %l2, i32 %l1, 1
  ret { i8, i32 } %l3
}
@p1 = internal global ptr @f1
define void @run_tests() {
  %v1 = load volatile i64, ptr addrspace(4) inttoptr (i16 32008 to ptr addrspace(4))
  %v2 = load volatile i40, ptr addrspace(4) inttoptr (i16 32003 to ptr addrspace(4))
  %v3 = load volatile i32, ptr addrspace(4) inttoptr (i16 32005 to ptr addrspace(4))
  %v4 = load volatile i32, ptr addrspace(4) inttoptr (i16 32004 to ptr addrspace(4))
  %v5 = load volatile i16, ptr addrspace(4) inttoptr (i16 32002 to ptr addrspace(4))
  %v6 = call double @f0(i64 %v1, i40 %v2, i32 %v3, i32 %v4, i16 %v5)
  store volatile double %v6, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4))
  %v7 = load volatile i64, ptr addrspace(4) inttoptr (i16 32008 to ptr addrspace(4))
  %v8 = load volatile i40, ptr addrspace(4) inttoptr (i16 32003 to ptr addrspace(4))
  %v9 = load volatile i32, ptr addrspace(4) inttoptr (i16 32005 to ptr addrspace(4))
  %v10 = load volatile i32, ptr addrspace(4) inttoptr (i16 32004 to ptr addrspace(4))
  %v11 = load volatile i16, ptr addrspace(4) inttoptr (i16 32002 to ptr addrspace(4))
  %v12 = load volatile ptr, ptr @p0
  %v13 = call double %v12(i64 %v7, i40 %v8, i32 %v9, i32 %v10, i16 %v11)
  store volatile double %v13, ptr addrspace(4) inttoptr (i16 31752 to ptr addrspace(4))
  %v14 = load volatile double, ptr addrspace(4) inttoptr (i16 32008 to ptr addrspace(4))
  %v15 = call { i8, i32 } @f1(double %v14)
  %v16 = extractvalue { i8, i32 } %v15, 0
  store volatile i8 %v16, ptr addrspace(4) inttoptr (i16 31760 to ptr addrspace(4))
  %v17 = extractvalue { i8, i32 } %v15, 1
  store volatile i32 %v17, ptr addrspace(4) inttoptr (i16 31761 to ptr addrspace(4))
  %v18 = load volatile double, ptr addrspace(4) inttoptr (i16 32008 to ptr addrspace(4))
  %v19 = load volatile ptr, ptr @p1
  %v20 = call { i8, i32 } %v19(double %v18)
  %v21 = extractvalue { i8, i32 } %v20, 0
  store volatile i8 %v21, ptr addrspace(4) inttoptr (i16 31765 to ptr addrspace(4))
  %v22 = extractvalue { i8, i32 } %v20, 1
  store volatile i32 %v22, ptr addrspace(4) inttoptr (i16 31766 to ptr addrspace(4))
  ret void
}
