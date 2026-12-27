; RUN: => 85 7e 11 fc 3c e7 e7 17 20 90 c1 13 00 07 07 01 4d 00 00  85 7e 11 fc 3c e7 e7 17 20 90 c1 13 00 07 07 01 4d 00 00
; Every operation that reads and changes a byte: the old values, the last one, two exchanges that compare, and
; what changed in IE. The operations clear EA and put it back to what it was, first off and then on.
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
@cell = internal global i8 0
@pos = internal global i16 31744

define void @put(i8 %v) noinline {
  %at = load i16, ptr @pos
  %p = inttoptr i16 %at to ptr addrspace(4)
  store volatile i8 %v, ptr addrspace(4) %p
  %next = add i16 %at, 1
  store i16 %next, ptr @pos
  ret void
}

define void @operations() noinline {
  %before = load volatile i8, ptr addrspace(7) inttoptr (i8 -88 to ptr addrspace(7))
  store volatile i8 0, ptr @cell
  %zero = load volatile i8, ptr @cell
  store atomic i8 -123, ptr @cell seq_cst, align 1
  %v0 = xor i8 %zero, 126
  %r0 = atomicrmw xchg ptr @cell, i8 %v0 seq_cst
  call void @put(i8 %r0)
  %v1 = xor i8 %zero, -109
  %r1 = atomicrmw add ptr @cell, i8 %v1 seq_cst
  call void @put(i8 %r1)
  %v2 = xor i8 %zero, 21
  %r2 = atomicrmw sub ptr @cell, i8 %v2 seq_cst
  call void @put(i8 %r2)
  %v3 = xor i8 %zero, 60
  %r3 = atomicrmw and ptr @cell, i8 %v3 seq_cst
  call void @put(i8 %r3)
  %v4 = xor i8 %zero, 90
  %r4 = atomicrmw nand ptr @cell, i8 %v4 seq_cst
  call void @put(i8 %r4)
  %v5 = xor i8 %zero, -127
  %r5 = atomicrmw or ptr @cell, i8 %v5 seq_cst
  call void @put(i8 %r5)
  %v6 = xor i8 %zero, -16
  %r6 = atomicrmw xor ptr @cell, i8 %v6 seq_cst
  call void @put(i8 %r6)
  %v7 = xor i8 %zero, 32
  %r7 = atomicrmw max ptr @cell, i8 %v7 seq_cst
  call void @put(i8 %r7)
  %v8 = xor i8 %zero, -112
  %r8 = atomicrmw min ptr @cell, i8 %v8 seq_cst
  call void @put(i8 %r8)
  %v9 = xor i8 %zero, -63
  %r9 = atomicrmw umax ptr @cell, i8 %v9 seq_cst
  call void @put(i8 %r9)
  %v10 = xor i8 %zero, 19
  %r10 = atomicrmw umin ptr @cell, i8 %v10 seq_cst
  call void @put(i8 %r10)
  %v11 = xor i8 %zero, 19
  %r11 = atomicrmw uinc_wrap ptr @cell, i8 %v11 seq_cst
  call void @put(i8 %r11)
  %v12 = xor i8 %zero, 7
  %r12 = atomicrmw udec_wrap ptr @cell, i8 %v12 seq_cst
  call void @put(i8 %r12)
  %last = load atomic i8, ptr @cell seq_cst, align 1
  call void @put(i8 %last)
  %c0 = cmpxchg ptr @cell, i8 %last, i8 77 acq_rel monotonic
  %c0.old = extractvalue { i8, i1 } %c0, 0
  %c0.ok = extractvalue { i8, i1 } %c0, 1
  %c0.b = zext i1 %c0.ok to i8
  call void @put(i8 %c0.old)
  call void @put(i8 %c0.b)
  %c1 = cmpxchg weak ptr @cell, i8 %last, i8 99 seq_cst seq_cst
  %c1.old = extractvalue { i8, i1 } %c1, 0
  %c1.ok = extractvalue { i8, i1 } %c1, 1
  %c1.b = zext i1 %c1.ok to i8
  call void @put(i8 %c1.old)
  call void @put(i8 %c1.b)
  %ie = load volatile i8, ptr addrspace(7) inttoptr (i8 -88 to ptr addrspace(7))
  %changed = xor i8 %ie, %before
  call void @put(i8 %changed)
  ret void
}

define void @run_tests() {
  call void @operations()
  %ie = load volatile i8, ptr addrspace(7) inttoptr (i8 -88 to ptr addrspace(7))
  %on = or i8 %ie, -128
  store volatile i8 %on, ptr addrspace(7) inttoptr (i8 -88 to ptr addrspace(7))
  call void @operations()
  ret void
}
