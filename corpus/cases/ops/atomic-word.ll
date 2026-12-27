; An interrupt can come between the two bytes of a word, so this must not look like an atomic access.
; REJECT: => unsupported atomic load: target supports atomics up to 1 bytes
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"

define void @run_tests() {
  %v = load atomic i16, ptr addrspace(4) inttoptr (i16 32000 to ptr addrspace(4)) acquire, align 2
  store i16 %v, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4)), align 1
  ret void
}
