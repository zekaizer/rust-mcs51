/* Startup for a plain 8052 under ucsim. Stack: from the end of the DATA globals up to 0xff,
   painted with 0xa5 so that the harness can read the high-water mark. */
.ifndef MCS51_LD    /* else the startup code of mcs51-ld comes before `_main` */
.section .vectors,"ax"
.globl reset
reset:
  ljmp __mcs51_start

.endif
.section .text.startup,"ax"
.ifndef MCS51_LD
.globl __mcs51_start
__mcs51_start:
  mov dptr, #__stack_start
  mov r0, dpl
.Lpaint:
  mov @r0, #0xa5
  inc r0
  cjne r0, #0, .Lpaint
  mov a, dpl
  dec a
  mov sp, a

  mov dptr, #__mcs51_idata_load
  mov r0, #__mcs51_idata_start
.Lidata:
  mov a, r0
  xrl a, #__mcs51_idata_end
  jz .Libss
  clr a
  movc a, @a+dptr
  mov @r0, a
  inc dptr
  inc r0
  sjmp .Lidata
.Libss:
  mov a, r0
  xrl a, #__stack_start
  jz .Lxdata
  mov @r0, #0
  inc r0
  sjmp .Libss

.Lxdata:
  mov dptr, #__mcs51_data_start
  mov r2, dpl
  mov r3, dph
  mov dptr, #__mcs51_data_end
  mov r4, dpl
  mov r5, dph
  mov dptr, #__mcs51_data_load
  mov r0, dpl
  mov r1, dph
.Lcopy:
  mov a, r2
  xrl a, r4
  jnz .Lcopy1
  mov a, r3
  xrl a, r5
  jz .Lbss
.Lcopy1:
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
  sjmp .Lcopy

.Lbss:
  mov dptr, #__bss_end
  mov r4, dpl
  mov r5, dph
  mov dptr, #__bss_start
.Lbss1:
  mov a, dpl
  xrl a, r4
  jnz .Lbss2
  mov a, dph
  xrl a, r5
  jz .Lrun
.Lbss2:
  clr a
  movx @dptr, a
  inc dptr
  sjmp .Lbss1

/* Same two input vectors and calls as ctest/main.c. The callee-saved bytes R2-R7 and those of the virtual registers after
   the first 8 are set to known values before each call; the harness checks them and SP at the end. */
.else
.globl _main
_main:
.endif
.Lrun:
  mov dptr, #vectors_a
  lcall load
  lcall seed_saved
  lcall run_tests
  mov dptr, #vectors_b
  lcall load
  lcall seed_saved
  lcall run_tests
.globl halt
halt:
  sjmp halt

load:
  mov r2, #0
.Lload1:
  mov a, r2
  movc a, @a+dptr
  mov r3, a
  mov r4, dpl
  mov r5, dph
  mov dpl, r2
  mov dph, #0x7d
  mov a, r3
  movx @dptr, a
  mov dpl, r4
  mov dph, r5
  inc r2
  cjne r2, #16, .Lload1
  ret

seed_saved:
  mov r0, #2
.Lseed1:
  mov a, r0
  orl a, #0x50
  mov @r0, a
  inc r0
  cjne r0, #8, .Lseed1
  mov r0, #__mcs51_registers+7   ; not preserved, but there are no others if there are 8
.Lseed2:
  mov a, r0
  orl a, #0x80
  mov @r0, a
  inc r0
  cjne r0, #__mcs51_registers_end, .Lseed2
  ret

.section .rodata.vectors,"a"
vectors_a:
  .byte 0xF0,0x05,0x34,0x92,0xA7,0x3B,0x78,0x56,0x34,0x12,0x07,0x00,0x1D,0x0B,0x05,0x02
vectors_b:
  .byte 0x7F,0x80,0xFF,0xFF,0x00,0x80,0x01,0x00,0x00,0x80,0xFD,0xFF,0x21,0x03,0xFA,0x09

/* llvm.trap; in its own section so that it is dropped when unused. Shows up as HANG. */
.section .text.abort,"ax"
.globl abort
abort:
  sjmp abort

/* Timer 0 for cases with interrupts: interrupt 1 every 256 - R7 machine cycles. */
.section .text.start_timer,"ax"
.globl start_timer
start_timer:
  mov 0x8c, r7      ; TH0
  mov 0x8a, r7      ; TL0
  mov 0x89, #2      ; TMOD: 8 bits with reload
  orl 0xa8, #0x82   ; IE: EA, ET0
  setb 0x8c         ; TR0
  ret
.section .text.stop_timer,"ax"
.globl stop_timer
stop_timer:
  clr 0x8c
  clr 0xaf
  ret
