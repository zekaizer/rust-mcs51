; For run.py --interrupts: timer 0 asks for an interrupt all the time, so that the handler runs between any two
; instructions of the case. It uses the registers, the runtime library and the stack like any other code.
target triple = "mcs51"

; The linker puts these calls around run_tests (--wrap). They change no register.
module asm ".section .text.__wrap_run_tests,\22ax\22"
module asm ".globl __wrap_run_tests"
module asm "__wrap_run_tests:"
module asm "  mov 0x8c, #0xff"
module asm "  mov 0x8a, #0xff"
module asm "  mov 0x89, #2"
module asm "  setb 0x8c"
module asm "  mov 0xa8, #0x82"
module asm "  lcall __real_run_tests"
module asm "  mov 0xa8, #0"
module asm "  clr 0x8c"
module asm "  ret"

@vector = internal constant ptr @between, section ".mcs51.vector.1"
@llvm.used = appending global [1 x ptr] [ptr @vector], section "llvm.metadata"

@count = internal global i16 1

define internal void @between() nounwind {
  %a = load volatile i16, ptr @count
  %q = udiv i16 -13, %a
  %r = urem i16 %q, 11
  %b = add i16 %a, %r
  %c = or i16 %b, 1
  store volatile i16 %c, ptr @count
  ret void
}
