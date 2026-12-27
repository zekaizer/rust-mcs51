; RUN: => ff 92 d2 35 70 ff ff 03 ff ff ff 92 d2 35 70 03
; Calls through every kind of signature: values from the input go through functions, directly and by address, as
; arguments in registers and on the stack and as parts of results. Generated; expected bytes from the generator.
target triple = "mcs51"
@sink = internal global i8 0
define internal void @noise(i8 %x) noinline {
  store volatile i8 %x, ptr @sink
  ret void
}
define internal { i16, i8, i8, float } @f0(float %a0) noinline {
  %loc = alloca [1 x i8], align 1, addrspace(2)
  store volatile i8 7, ptr addrspace(2) %loc
  %l1 = load volatile i16, ptr addrspace(4) inttoptr (i16 32002 to ptr addrspace(4))
  %l2 = load volatile i8, ptr addrspace(4) inttoptr (i16 32002 to ptr addrspace(4))
  %l3 = load volatile i8, ptr addrspace(4) inttoptr (i16 32013 to ptr addrspace(4))
  call void @noise(i8 3)
  %l4 = insertvalue { i16, i8, i8, float } undef, i16 %l1, 0
  %l5 = insertvalue { i16, i8, i8, float } %l4, i8 %l2, 1
  %l6 = insertvalue { i16, i8, i8, float } %l5, i8 %l3, 2
  %l7 = insertvalue { i16, i8, i8, float } %l6, float bitcast (i32 1882575506 to float), 3
  ret { i16, i8, i8, float } %l7
}
@p0 = internal global ptr @f0
define void @run_tests() {
  %v1 = load volatile float, ptr addrspace(4) inttoptr (i16 32008 to ptr addrspace(4))
  %v2 = call { i16, i8, i8, float } @f0(float %v1)
  %v3 = extractvalue { i16, i8, i8, float } %v2, 1
  store volatile i8 %v3, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4))
  %v4 = extractvalue { i16, i8, i8, float } %v2, 3
  store volatile float %v4, ptr addrspace(4) inttoptr (i16 31745 to ptr addrspace(4))
  %v5 = extractvalue { i16, i8, i8, float } %v2, 0
  store volatile i16 %v5, ptr addrspace(4) inttoptr (i16 31749 to ptr addrspace(4))
  %v6 = extractvalue { i16, i8, i8, float } %v2, 2
  store volatile i8 %v6, ptr addrspace(4) inttoptr (i16 31751 to ptr addrspace(4))
  %v7 = load volatile float, ptr addrspace(4) inttoptr (i16 32008 to ptr addrspace(4))
  %v8 = load volatile ptr, ptr @p0
  %v9 = call { i16, i8, i8, float } %v8(float %v7)
  %v10 = extractvalue { i16, i8, i8, float } %v9, 1
  store volatile i8 %v10, ptr addrspace(4) inttoptr (i16 31752 to ptr addrspace(4))
  %v11 = extractvalue { i16, i8, i8, float } %v9, 0
  store volatile i16 %v11, ptr addrspace(4) inttoptr (i16 31753 to ptr addrspace(4))
  %v12 = extractvalue { i16, i8, i8, float } %v9, 3
  store volatile float %v12, ptr addrspace(4) inttoptr (i16 31755 to ptr addrspace(4))
  %v13 = extractvalue { i16, i8, i8, float } %v9, 2
  store volatile i8 %v13, ptr addrspace(4) inttoptr (i16 31759 to ptr addrspace(4))
  ret void
}
