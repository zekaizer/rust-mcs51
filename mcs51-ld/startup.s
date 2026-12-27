/* Startup code. The linker script takes the sections that the profile asks for and the program needs, and puts them one
   after another in the order below, so that each falls through into the next. It also defines the symbols without a
   definition here; the immediate operands of `mov` are 8 bits wide, so addresses come as two symbols. `call` and `jmp`
   take two or three bytes, as the linker finds; `ljmp` has the three that lie in front of the first vector.

   All registers are free to use until `main` runs. */

.section .mcs51.start.reset,"ax"
  ljmp __mcs51_start

.section .mcs51.start.stack,"ax"
  .byte 0x75, 0x81, __mcs51_stack_start - 1   /* mov sp, #...; push increments SP first */

/* One pair per range of XDATA in the profile. */
.irp i, 0, 1, 2, 3, 4, 5, 6, 7
.section .mcs51.start.copy.\i,"ax"
  mov r0, #__mcs51_copy_\i\()_load_lo
  mov r1, #__mcs51_copy_\i\()_load_hi
  mov r2, #__mcs51_copy_\i\()_start_lo
  mov r3, #__mcs51_copy_\i\()_start_hi
  mov r4, #__mcs51_copy_\i\()_end_lo
  mov r5, #__mcs51_copy_\i\()_end_hi
  call __mcs51_copy

.section .mcs51.start.clear.\i,"ax"
  mov dptr, #__mcs51_clear_\i\()_start
  mov r4, #__mcs51_clear_\i\()_end_lo
  mov r5, #__mcs51_clear_\i\()_end_hi
  call __mcs51_clear
.endr

/* One pair for each range of internal RAM for variables, and one for the bytes with bit variables, of which only the
   second step is in use. An end at 0x100 is 0 in R0 too. */
.irp i, 0, 1, 2, 3, 4, 5, 6, 7, bits
.section .mcs51.start.copy_iram.\i,"ax"
  mov dptr, #__mcs51_copy_iram_\i\()_load
  mov r0, #__mcs51_copy_iram_\i\()_start_lo
1:
  clr a
  movc a, @a+dptr
  mov @r0, a
  inc dptr
  inc r0
  cjne r0, #__mcs51_copy_iram_\i\()_end_lo, 1b

.section .mcs51.start.clear_iram.\i,"ax"
  mov r0, #__mcs51_clear_iram_\i\()_start_lo
  clr a
  sjmp 2f
1:
  mov @r0, a
  inc r0
2:
  cjne r0, #__mcs51_clear_iram_\i\()_end_lo, 1b
.endr

.section .mcs51.start.main,"ax"
  jmp _main    /* `main` in C, and `extern "C" fn main` in Rust */

/* Copies CODE from R1:R0 to XDATA from R3:R2 up to, not including, R5:R4. */
.section .text.__mcs51_copy,"ax"
__mcs51_copy:
  sjmp 2f
1:
  mov dpl, r0
  mov dph, r1
  clr a
  movc a, @a+dptr
  inc dptr
  mov r0, dpl
  mov r1, dph
  mov dpl, r2
  mov dph, r3
  movx @dptr, a
  inc dptr
  mov r2, dpl
  mov r3, dph
2:
  mov a, r2
  xrl a, r4
  jnz 1b
  mov a, r3
  xrl a, r5
  jnz 1b
  ret

/* Clears XDATA from DPTR up to, not including, R5:R4. */
.section .text.__mcs51_clear,"ax"
__mcs51_clear:
  sjmp 2f
1:
  clr a
  movx @dptr, a
  inc dptr
2:
  mov a, dpl
  xrl a, r4
  jnz 1b
  mov a, dph
  xrl a, r5
  jnz 1b
  ret
