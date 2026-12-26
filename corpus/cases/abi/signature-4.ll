; RUN: => 21 03 00 00 21 03 80 ff 01 80 ff 01
; Calls through every kind of signature: values from the input go through functions, directly and by address, as
; arguments in registers and on the stack and as parts of results. Generated; expected bytes from the generator.
target triple = "mcs51"
@sink = internal global i8 0
define internal void @noise(i8 %x) noinline {
  store volatile i8 %x, ptr @sink
  ret void
}
define internal { ptr, i1 } @f0(i32 %a0, i64 %a1) noinline {
  %l1 = load volatile ptr, ptr addrspace(4) inttoptr (i16 32012 to ptr addrspace(4))
  %l2 = load volatile i8, ptr addrspace(4) inttoptr (i16 32014 to ptr addrspace(4))
  %l3 = trunc i8 %l2 to i1
  %l4 = insertvalue { ptr, i1 } undef, ptr %l1, 0
  %l5 = insertvalue { ptr, i1 } %l4, i1 %l3, 1
  ret { ptr, i1 } %l5
}
@p0 = internal global ptr @f0
define internal { i1, i16 } @f1(i40 %a0, i32 %a1) noinline {
  %l1 = load volatile i8, ptr addrspace(4) inttoptr (i16 32010 to ptr addrspace(4))
  %l2 = trunc i8 %l1 to i1
  %l3 = load volatile i16, ptr addrspace(4) inttoptr (i16 32001 to ptr addrspace(4))
  call void @noise(i8 3)
  %l4 = insertvalue { i1, i16 } undef, i1 %l2, 0
  %l5 = insertvalue { i1, i16 } %l4, i16 %l3, 1
  ret { i1, i16 } %l5
}
@p1 = internal global ptr @f1
define void @run_tests() {
  %v1 = load volatile i32, ptr addrspace(4) inttoptr (i16 32012 to ptr addrspace(4))
  %v2 = load volatile i64, ptr addrspace(4) inttoptr (i16 32005 to ptr addrspace(4))
  %v3 = call { ptr, i1 } @f0(i32 %v1, i64 %v2)
  %v4 = extractvalue { ptr, i1 } %v3, 0
  store volatile ptr %v4, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4))
  %v5 = extractvalue { ptr, i1 } %v3, 1
  %v6 = zext i1 %v5 to i8
  store volatile i8 %v6, ptr addrspace(4) inttoptr (i16 31746 to ptr addrspace(4))
  %v7 = load volatile i32, ptr addrspace(4) inttoptr (i16 32012 to ptr addrspace(4))
  %v8 = load volatile i64, ptr addrspace(4) inttoptr (i16 32005 to ptr addrspace(4))
  %v9 = load volatile ptr, ptr @p0
  %v10 = call { ptr, i1 } %v9(i32 %v7, i64 %v8)
  %v11 = extractvalue { ptr, i1 } %v10, 1
  %v12 = zext i1 %v11 to i8
  store volatile i8 %v12, ptr addrspace(4) inttoptr (i16 31747 to ptr addrspace(4))
  %v13 = extractvalue { ptr, i1 } %v10, 0
  store volatile ptr %v13, ptr addrspace(4) inttoptr (i16 31748 to ptr addrspace(4))
  %v14 = load volatile i40, ptr addrspace(4) inttoptr (i16 32006 to ptr addrspace(4))
  %v15 = load volatile i32, ptr addrspace(4) inttoptr (i16 32010 to ptr addrspace(4))
  %v16 = call { i1, i16 } @f1(i40 %v14, i32 %v15)
  %v17 = extractvalue { i1, i16 } %v16, 1
  store volatile i16 %v17, ptr addrspace(4) inttoptr (i16 31750 to ptr addrspace(4))
  %v18 = extractvalue { i1, i16 } %v16, 0
  %v19 = zext i1 %v18 to i8
  store volatile i8 %v19, ptr addrspace(4) inttoptr (i16 31752 to ptr addrspace(4))
  %v20 = load volatile i40, ptr addrspace(4) inttoptr (i16 32006 to ptr addrspace(4))
  %v21 = load volatile i32, ptr addrspace(4) inttoptr (i16 32010 to ptr addrspace(4))
  %v22 = load volatile ptr, ptr @p1
  %v23 = call { i1, i16 } %v22(i40 %v20, i32 %v21)
  %v24 = extractvalue { i1, i16 } %v23, 1
  store volatile i16 %v24, ptr addrspace(4) inttoptr (i16 31753 to ptr addrspace(4))
  %v25 = extractvalue { i1, i16 } %v23, 0
  %v26 = zext i1 %v25 to i8
  store volatile i8 %v26, ptr addrspace(4) inttoptr (i16 31755 to ptr addrspace(4))
  ret void
}
