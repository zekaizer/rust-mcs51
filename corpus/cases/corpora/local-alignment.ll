; XFAIL(idata): => 00 00
; RUN(xdata): => 00 00
; Wrong code. The low bits of the address of a local that asks for an alignment, as every #[repr(align(2))] does. On the
; hardware stack the alignment is dropped without a message. Three bytes each: one of the two is at an odd address.
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
define void @run_tests() {
  %a = alloca [3 x i8], align 2
  %b = alloca [3 x i8], align 2
  store volatile ptr %a, ptr addrspace(4) inttoptr (i16 31808 to ptr addrspace(4))
  store volatile ptr %b, ptr addrspace(4) inttoptr (i16 31810 to ptr addrspace(4))
  %x = load volatile i8, ptr addrspace(4) inttoptr (i16 31808 to ptr addrspace(4))
  %y = load volatile i8, ptr addrspace(4) inttoptr (i16 31810 to ptr addrspace(4))
  %1 = and i8 %x, 1
  %2 = and i8 %y, 1
  store volatile i8 %1, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4))
  store volatile i8 %2, ptr addrspace(4) inttoptr (i16 31745 to ptr addrspace(4))
  ret void
}
