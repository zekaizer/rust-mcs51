/* Start-up of the programs that run in ucsim, until the toolchain brings its own: stack, variables, main. */
.section .vectors,"ax"
.globl reset
reset:
  ljmp start

.section .startup,"ax"
start:
  mov sp, #__stack_start - 1
  mov r0, #0x7f
  clr a
.Liram:
  mov @r0, a
  djnz r0, .Liram

  mov dptr, #__mcs51_idata_load
  mov r0, #__mcs51_idata_start
.Lidata:
  mov a, r0
  xrl a, #__mcs51_idata_end
  jz .Ldata
  clr a
  movc a, @a+dptr
  mov @r0, a
  inc dptr
  inc r0
  sjmp .Lidata
.Ldata:

  /* .data: R2-R3 from, DPTR to, R4-R5 count */
  mov dptr, #__mcs51_data_size
  mov r4, dpl
  mov r5, dph
  mov dptr, #__mcs51_data_load
  mov r2, dpl
  mov r3, dph
  mov dptr, #__mcs51_data_start
.Lcopy:
  mov a, r4
  orl a, r5
  jz .Lbss
  push dpl
  push dph
  mov dpl, r2
  mov dph, r3
  clr a
  movc a, @a+dptr
  inc dptr
  mov r2, dpl
  mov r3, dph
  pop dph
  pop dpl
  movx @dptr, a
  inc dptr
  mov a, r4
  jnz .Lcopy1
  dec r5
.Lcopy1:
  dec r4
  sjmp .Lcopy

.Lbss:
  mov dptr, #__bss_size
  mov r4, dpl
  mov r5, dph
  mov dptr, #__bss_start
.Lbss1:
  mov a, r4
  orl a, r5
  jz .Lmain
  clr a
  movx @dptr, a
  inc dptr
  mov a, r4
  jnz .Lbss2
  dec r5
.Lbss2:
  dec r4
  sjmp .Lbss1
.Lmain:
  ljmp _main

/* llvm.trap */
.globl abort
abort:
  sjmp abort
