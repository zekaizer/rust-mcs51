; RUN: => 7f 80 00 00 ff 21 7f 80 ff ff 00 80 01 00 00 80 fd ff 21 03 fa 09 7f 80 7f 80 ff ff 00 80 01 00 00 80 fd ff 21 03 fa 09 00 00 ff 21
; Calls through every kind of signature: values from the input go through functions, directly and by address, as
; arguments in registers and on the stack and as parts of results. Generated; expected bytes from the generator.
target triple = "mcs51"
@sink = internal global i8 0
define internal void @noise(i8 %x) noinline {
  store volatile i8 %x, ptr @sink
  ret void
}
define internal { i128, ptr, i16, i16 } @f0(i8 %a0, i16 %a1, i16 %a2, i128 %a3, i24 %a4, i16 %a5) noinline {
  %l1 = load volatile ptr, ptr addrspace(4) inttoptr (i16 32000 to ptr addrspace(4))
  %l2 = load volatile i16, ptr addrspace(4) inttoptr (i16 32007 to ptr addrspace(4))
  %l3 = insertvalue { i128, ptr, i16, i16 } undef, i128 %a3, 0
  %l4 = insertvalue { i128, ptr, i16, i16 } %l3, ptr %l1, 1
  %l5 = insertvalue { i128, ptr, i16, i16 } %l4, i16 %l2, 2
  %l6 = insertvalue { i128, ptr, i16, i16 } %l5, i16 %a5, 3
  ret { i128, ptr, i16, i16 } %l6
}
@p0 = internal global ptr @f0
define void @run_tests() {
  %v1 = load volatile i8, ptr addrspace(4) inttoptr (i16 32002 to ptr addrspace(4))
  %v2 = load volatile i16, ptr addrspace(4) inttoptr (i16 32008 to ptr addrspace(4))
  %v3 = load volatile i16, ptr addrspace(4) inttoptr (i16 32002 to ptr addrspace(4))
  %v4 = load volatile i128, ptr addrspace(4) inttoptr (i16 32000 to ptr addrspace(4))
  %v5 = load volatile i24, ptr addrspace(4) inttoptr (i16 32010 to ptr addrspace(4))
  %v6 = load volatile i16, ptr addrspace(4) inttoptr (i16 32011 to ptr addrspace(4))
  %v7 = call { i128, ptr, i16, i16 } @f0(i8 %v1, i16 %v2, i16 %v3, i128 %v4, i24 %v5, i16 %v6)
  %v8 = extractvalue { i128, ptr, i16, i16 } %v7, 1
  store volatile ptr %v8, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4))
  %v9 = extractvalue { i128, ptr, i16, i16 } %v7, 2
  store volatile i16 %v9, ptr addrspace(4) inttoptr (i16 31746 to ptr addrspace(4))
  %v10 = extractvalue { i128, ptr, i16, i16 } %v7, 3
  store volatile i16 %v10, ptr addrspace(4) inttoptr (i16 31748 to ptr addrspace(4))
  %v11 = extractvalue { i128, ptr, i16, i16 } %v7, 0
  store volatile i128 %v11, ptr addrspace(4) inttoptr (i16 31750 to ptr addrspace(4))
  %v12 = load volatile i8, ptr addrspace(4) inttoptr (i16 32002 to ptr addrspace(4))
  %v13 = load volatile i16, ptr addrspace(4) inttoptr (i16 32008 to ptr addrspace(4))
  %v14 = load volatile i16, ptr addrspace(4) inttoptr (i16 32002 to ptr addrspace(4))
  %v15 = load volatile i128, ptr addrspace(4) inttoptr (i16 32000 to ptr addrspace(4))
  %v16 = load volatile i24, ptr addrspace(4) inttoptr (i16 32010 to ptr addrspace(4))
  %v17 = load volatile i16, ptr addrspace(4) inttoptr (i16 32011 to ptr addrspace(4))
  %v18 = load volatile ptr, ptr @p0
  %v19 = call { i128, ptr, i16, i16 } %v18(i8 %v12, i16 %v13, i16 %v14, i128 %v15, i24 %v16, i16 %v17)
  %v20 = extractvalue { i128, ptr, i16, i16 } %v19, 1
  store volatile ptr %v20, ptr addrspace(4) inttoptr (i16 31766 to ptr addrspace(4))
  %v21 = extractvalue { i128, ptr, i16, i16 } %v19, 0
  store volatile i128 %v21, ptr addrspace(4) inttoptr (i16 31768 to ptr addrspace(4))
  %v22 = extractvalue { i128, ptr, i16, i16 } %v19, 2
  store volatile i16 %v22, ptr addrspace(4) inttoptr (i16 31784 to ptr addrspace(4))
  %v23 = extractvalue { i128, ptr, i16, i16 } %v19, 3
  store volatile i16 %v23, ptr addrspace(4) inttoptr (i16 31786 to ptr addrspace(4))
  ret void
}
