; RUN: => ff 00 80 01 00 00 80 fd 00 00 80 fd 09 21 e6 09 21 e6 00 00 80 fd ff 00 80 01 00 00 80 fd 21 03 21 03
; Calls through every kind of signature: values from the input go through functions, directly and by address, as
; arguments in registers and on the stack and as parts of results. Generated; expected bytes from the generator.
target triple = "mcs51"
@sink = internal global i8 0
define internal void @noise(i8 %x) noinline {
  store volatile i8 %x, ptr @sink
  ret void
}
define internal { i64, i32, i24 } @f0(i128 %a0) noinline {
  %loc = alloca [1 x i8], align 1, addrspace(2)
  store volatile i8 7, ptr addrspace(2) %loc
  %l1 = load volatile i64, ptr addrspace(4) inttoptr (i16 32003 to ptr addrspace(4))
  %l2 = load volatile i32, ptr addrspace(4) inttoptr (i16 32007 to ptr addrspace(4))
  %l3 = insertvalue { i64, i32, i24 } undef, i64 %l1, 0
  %l4 = insertvalue { i64, i32, i24 } %l3, i32 %l2, 1
  %l5 = insertvalue { i64, i32, i24 } %l4, i24 15081737, 2
  ret { i64, i32, i24 } %l5
}
@p0 = internal global ptr @f0
define internal i16 @f1(i128 %a0, i1 zeroext %a1, i8 %a2) noinline {
  %loc = alloca [2 x i8], align 1, addrspace(2)
  store volatile i8 7, ptr addrspace(2) %loc
  %l1 = load volatile i16, ptr addrspace(4) inttoptr (i16 32012 to ptr addrspace(4))
  call void @noise(i8 3)
  ret i16 %l1
}
@p1 = internal global ptr @f1
define void @run_tests() {
  %v1 = load volatile i128, ptr addrspace(4) inttoptr (i16 32000 to ptr addrspace(4))
  %v2 = call { i64, i32, i24 } @f0(i128 %v1)
  %v3 = extractvalue { i64, i32, i24 } %v2, 0
  store volatile i64 %v3, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4))
  %v4 = extractvalue { i64, i32, i24 } %v2, 1
  store volatile i32 %v4, ptr addrspace(4) inttoptr (i16 31752 to ptr addrspace(4))
  %v5 = extractvalue { i64, i32, i24 } %v2, 2
  store volatile i24 %v5, ptr addrspace(4) inttoptr (i16 31756 to ptr addrspace(4))
  %v6 = load volatile i128, ptr addrspace(4) inttoptr (i16 32000 to ptr addrspace(4))
  %v7 = load volatile ptr, ptr @p0
  %v8 = call { i64, i32, i24 } %v7(i128 %v6)
  %v9 = extractvalue { i64, i32, i24 } %v8, 2
  store volatile i24 %v9, ptr addrspace(4) inttoptr (i16 31759 to ptr addrspace(4))
  %v10 = extractvalue { i64, i32, i24 } %v8, 1
  store volatile i32 %v10, ptr addrspace(4) inttoptr (i16 31762 to ptr addrspace(4))
  %v11 = extractvalue { i64, i32, i24 } %v8, 0
  store volatile i64 %v11, ptr addrspace(4) inttoptr (i16 31766 to ptr addrspace(4))
  %v12 = load volatile i128, ptr addrspace(4) inttoptr (i16 32000 to ptr addrspace(4))
  %v13 = load volatile i8, ptr addrspace(4) inttoptr (i16 32013 to ptr addrspace(4))
  %v14 = trunc i8 %v13 to i1
  %v15 = load volatile i8, ptr addrspace(4) inttoptr (i16 32004 to ptr addrspace(4))
  %v16 = call i16 @f1(i128 %v12, i1 zeroext %v14, i8 %v15)
  store volatile i16 %v16, ptr addrspace(4) inttoptr (i16 31774 to ptr addrspace(4))
  %v17 = load volatile i128, ptr addrspace(4) inttoptr (i16 32000 to ptr addrspace(4))
  %v18 = load volatile i8, ptr addrspace(4) inttoptr (i16 32013 to ptr addrspace(4))
  %v19 = trunc i8 %v18 to i1
  %v20 = load volatile i8, ptr addrspace(4) inttoptr (i16 32004 to ptr addrspace(4))
  %v21 = load volatile ptr, ptr @p1
  %v22 = call i16 %v21(i128 %v17, i1 zeroext %v19, i8 %v20)
  store volatile i16 %v22, ptr addrspace(4) inttoptr (i16 31776 to ptr addrspace(4))
  ret void
}
