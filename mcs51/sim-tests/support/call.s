/* A function at 0x0033 for calls with registers. It writes what it gets to XDATA 0x7B00, R0 to R7, B, DPH, DPL, A, and
   leaves the complement of each byte, 0x55AA in DPTR, and the carry set. */
.section .mcs51.vector.6,"ax"
  ljmp record

.text
record:
  push 0xe0
  push 0x82
  push 0x83
  mov dptr, #0x7b00
.irp n, 0, 1, 2, 3, 4, 5, 6, 7
  mov a, r\n
  movx @dptr, a
  inc dptr
  cpl a
  mov r\n, a
.endr
  mov a, b
  movx @dptr, a
  inc dptr
  cpl a
  mov b, a
  pop 0xe0
  movx @dptr, a
  inc dptr
  pop 0xe0
  movx @dptr, a
  inc dptr
  pop 0xe0
  movx @dptr, a
  cpl a
  mov dptr, #0x55aa
  setb c
  ret
