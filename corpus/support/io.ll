; What io.rs cannot say: an access to XDATA by number.
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
define i8 @io_read(i16 %address) alwaysinline nounwind {
  %p = inttoptr i16 %address to ptr addrspace(4)
  %v = load volatile i8, ptr addrspace(4) %p
  ret i8 %v
}
define void @io_write(i16 %address, i8 %value) alwaysinline nounwind {
  %p = inttoptr i16 %address to ptr addrspace(4)
  store volatile i8 %value, ptr addrspace(4) %p
  ret void
}

; A case in Rust has `extern "C" fn run_tests`, that is, the convention and the name of SDCC. The startup code and the
; harness expect ours, for all languages.
declare x86_stdcallcc void @_run_tests()
define void @run_tests() minsize nounwind optsize {
  call x86_stdcallcc void @_run_tests()
  ret void
}
