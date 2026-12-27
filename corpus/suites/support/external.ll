; What an external test needs around it on the 8051. The startup code calls run_tests twice; the test runs once, on the
; second call, so that the registers it must keep are checked afterwards. XDATA 0x7C00 says how the run ended:
; 'S' started, 'E' came back, 'A' assertion, 'P' panic inside core, 'X' exit. 0x7C01: line or exit code, low byte first.
; 0x7C04-0x7CFF belong to support/libc.c; hash and length start at 0. Works whatever memory a plain pointer means.
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
@called = internal addrspace(4) global i8 0
declare void @external_test()
declare void @halt() noreturn

define void @run_tests() nounwind {
  %again = load i8, ptr addrspace(4) @called
  %first = icmp eq i8 %again, 0
  br i1 %first, label %wait, label %test
wait:
  store i8 1, ptr addrspace(4) @called
  ret void
test:
  call void @report(i8 83, i16 0)
  store volatile i32 0, ptr addrspace(4) inttoptr (i16 31748 to ptr addrspace(4))
  call void @external_test()
  store volatile i8 69, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4))
  ret void
}
define internal void @report(i8 %end, i16 %code) noinline nounwind {
  store volatile i16 %code, ptr addrspace(4) inttoptr (i16 31745 to ptr addrspace(4))
  store volatile i8 %end, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4))
  ret void
}
define internal void @stop(i8 %end, i16 %code) noinline noreturn nounwind {
  call void @report(i8 %end, i16 %code)
  call void @halt() noreturn
  unreachable
}
define void @__external_assert(i16 %line) noreturn nounwind {
  call void @stop(i8 65, i16 %line) noreturn
  unreachable
}
define void @__external_panic() noreturn nounwind {
  call void @stop(i8 80, i16 0) noreturn
  unreachable
}
define void @__external_exit(i16 %code) noreturn nounwind {
  call void @stop(i8 88, i16 %code) noreturn
  unreachable
}
