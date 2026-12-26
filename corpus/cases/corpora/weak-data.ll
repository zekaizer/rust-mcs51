; XFAIL(xdata): => 01
; RUN(idata): => 01
; A variable that nobody defines, declared weak: its address is null. The linker refuses it as an address outside of
; XDATA.
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
@missing = extern_weak global i16
define void @run_tests() {
  %null = icmp eq ptr @missing, null
  %v = zext i1 %null to i8
  store volatile i8 %v, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4))
  ret void
}
