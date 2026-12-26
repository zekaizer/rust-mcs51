; XFAIL: => 01
; The address, as a number, of another name of a constant, as Rust makes for a static that another crate defines
; (extern_item_impls). The constant is in CODE, but its other name is taken for one in RAM, and the linker refuses that.
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
@constant = constant i16 4660
@name = alias i16, ptr @constant
define void @run_tests() {
  store volatile i16 ptrtoint (ptr @name to i16), ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4))
  %a = load volatile i16, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4))
  %same = icmp eq i16 %a, ptrtoint (ptr @constant to i16)
  %v = zext i1 %same to i8
  store volatile i8 %v, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4))
  ret void
}
