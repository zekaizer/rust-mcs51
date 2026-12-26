; RUN: => 00 34 01 00 00 00 92 00 34 01 00 00 00 ff
; Failed because a branch on a signed byte compare held one operand in R1, and a spill before the subtraction put its address there.
target triple = "mcs51"

@pos = global i8 0

define void @put(i8 %v) {
  %p = load i8, ptr @pos, align 1
  %i = zext i8 %p to i16
  %q = getelementptr i8, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4)), i16 %i
  store i8 %v, ptr addrspace(4) %q, align 1
  %n = add i8 %p, 1
  store i8 %n, ptr @pos, align 1
  ret void
}

define void @run_tests() {
entry:
  %v19 = load i16, ptr addrspace(4) inttoptr (i16 32003 to ptr addrspace(4)), align 1
  %v24 = trunc i16 %v19 to i8
  %v26 = icmp sgt i8 %v24, 0
  br i1 %v26, label %then27, label %join27

then27:                                           ; preds = %entry
  %v30 = load i40, ptr addrspace(4) null, align 1
  %extract.t3 = trunc i40 %v30 to i8
  br label %join27

join27:                                           ; preds = %then27, %entry
  %v34.off0 = phi i8 [ 0, %then27 ], [ 52, %entry ]
  %v34.off8 = phi i8 [ 0, %then27 ], [ 1, %entry ]
  %v34.off16 = phi i8 [ %extract.t3, %then27 ], [ 0, %entry ]
  %v34.off24 = phi i8 [ 1, %then27 ], [ 0, %entry ]
  call void @put(i8 0)
  call void @put(i8 %v34.off0)
  call void @put(i8 %v34.off8)
  call void @put(i8 %v34.off16)
  call void @put(i8 %v34.off24)
  call void @put(i8 0)
  call void @put(i8 %v24)
  ret void
}
