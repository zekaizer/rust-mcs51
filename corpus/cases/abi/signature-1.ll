; RUN: => 80 ff ff 00 80 00 00 80 ff ff 00 80 03 fa 03 fa
; Calls through every kind of signature: values from the input go through functions, directly and by address, as
; arguments in registers and on the stack and as parts of results. Generated; expected bytes from the generator.
target triple = "mcs51"
@sink = internal global i8 0
define internal void @noise(i8 %x) noinline {
  store volatile i8 %x, ptr @sink
  ret void
}
define internal { i40, i8 } @f0(i32 %a0, double %a1, i16 %a2, ptr %a3, i8 %a4) noinline {
  %loc = alloca [2 x i8], align 1, addrspace(2)
  store volatile i8 7, ptr addrspace(2) %loc
  %l1 = load volatile i40, ptr addrspace(4) inttoptr (i16 32001 to ptr addrspace(4))
  call void @noise(i8 3)
  %l2 = insertvalue { i40, i8 } undef, i40 %l1, 0
  %l3 = insertvalue { i40, i8 } %l2, i8 %a4, 1
  ret { i40, i8 } %l3
}
@p0 = internal global ptr @f0
define internal i16 @f1(i64 %a0, float %a1, i32 %a2, i16 %a3) noinline {
  ret i16 %a3
}
@p1 = internal global ptr @f1
define void @run_tests() {
  %v1 = load volatile i32, ptr addrspace(4) inttoptr (i16 32007 to ptr addrspace(4))
  %v2 = load volatile double, ptr addrspace(4) inttoptr (i16 32004 to ptr addrspace(4))
  %v3 = load volatile i16, ptr addrspace(4) inttoptr (i16 32014 to ptr addrspace(4))
  %v4 = load volatile ptr, ptr addrspace(4) inttoptr (i16 32002 to ptr addrspace(4))
  %v5 = load volatile i8, ptr addrspace(4) inttoptr (i16 32004 to ptr addrspace(4))
  %v6 = call { i40, i8 } @f0(i32 %v1, double %v2, i16 %v3, ptr %v4, i8 %v5)
  %v7 = extractvalue { i40, i8 } %v6, 0
  store volatile i40 %v7, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4))
  %v8 = extractvalue { i40, i8 } %v6, 1
  store volatile i8 %v8, ptr addrspace(4) inttoptr (i16 31749 to ptr addrspace(4))
  %v9 = load volatile i32, ptr addrspace(4) inttoptr (i16 32007 to ptr addrspace(4))
  %v10 = load volatile double, ptr addrspace(4) inttoptr (i16 32004 to ptr addrspace(4))
  %v11 = load volatile i16, ptr addrspace(4) inttoptr (i16 32014 to ptr addrspace(4))
  %v12 = load volatile ptr, ptr addrspace(4) inttoptr (i16 32002 to ptr addrspace(4))
  %v13 = load volatile i8, ptr addrspace(4) inttoptr (i16 32004 to ptr addrspace(4))
  %v14 = load volatile ptr, ptr @p0
  %v15 = call { i40, i8 } %v14(i32 %v9, double %v10, i16 %v11, ptr %v12, i8 %v13)
  %v16 = extractvalue { i40, i8 } %v15, 1
  store volatile i8 %v16, ptr addrspace(4) inttoptr (i16 31750 to ptr addrspace(4))
  %v17 = extractvalue { i40, i8 } %v15, 0
  store volatile i40 %v17, ptr addrspace(4) inttoptr (i16 31751 to ptr addrspace(4))
  %v18 = load volatile i64, ptr addrspace(4) inttoptr (i16 32000 to ptr addrspace(4))
  %v19 = load volatile float, ptr addrspace(4) inttoptr (i16 32004 to ptr addrspace(4))
  %v20 = load volatile i32, ptr addrspace(4) inttoptr (i16 32003 to ptr addrspace(4))
  %v21 = load volatile i16, ptr addrspace(4) inttoptr (i16 32013 to ptr addrspace(4))
  %v22 = call i16 @f1(i64 %v18, float %v19, i32 %v20, i16 %v21)
  store volatile i16 %v22, ptr addrspace(4) inttoptr (i16 31756 to ptr addrspace(4))
  %v23 = load volatile i64, ptr addrspace(4) inttoptr (i16 32000 to ptr addrspace(4))
  %v24 = load volatile float, ptr addrspace(4) inttoptr (i16 32004 to ptr addrspace(4))
  %v25 = load volatile i32, ptr addrspace(4) inttoptr (i16 32003 to ptr addrspace(4))
  %v26 = load volatile i16, ptr addrspace(4) inttoptr (i16 32013 to ptr addrspace(4))
  %v27 = load volatile ptr, ptr @p1
  %v28 = call i16 %v27(i64 %v23, float %v24, i32 %v25, i16 %v26)
  store volatile i16 %v28, ptr addrspace(4) inttoptr (i16 31758 to ptr addrspace(4))
  ret void
}
