; RUN: => 0a 41 f0 25 06 7f 41 7f 40 06
; Optimizers merge calls and loads that differ in a pointer only. The memory of the pointer is still known on each way
; into the merged instructions, so they work with constants and buffers.
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"

@table = internal constant [4 x i8] c"\01\02\03\04"
@text = internal constant [4 x i8] c"ABCD"

define internal fastcc i8 @sum(ptr %p, i8 %n) noinline {
entry:
  br label %loop
loop:
  %i = phi i8 [ 0, %entry ], [ %i.next, %loop ]
  %s = phi i8 [ 0, %entry ], [ %s.next, %loop ]
  %q = getelementptr i8, ptr %p, i8 %i
  %x = load i8, ptr %q
  %s.next = add i8 %s, %x
  %i.next = add i8 %i, 1
  %more = icmp ne i8 %i.next, %n
  br i1 %more, label %loop, label %done
done:
  ret i8 %s.next
}

define void @run_tests() {
entry:
  %buf = alloca [4 x i8], addrspace(2)
  %b = addrspacecast ptr addrspace(2) %buf to ptr
  %in = load volatile i8, ptr addrspace(4) inttoptr (i16 32000 to ptr addrspace(4))
  store i8 %in, ptr %b
  %b1 = getelementptr i8, ptr %b, i8 1
  store i8 65, ptr %b1
  %high = icmp slt i8 %in, 0
  br i1 %high, label %first, label %second

first:
  br label %merge
second:
  br label %merge

merge:                                            ; a call, and a load through another merged pointer
  %p = phi ptr [ @table, %first ], [ %b, %second ]
  %n = phi i8 [ 4, %first ], [ 1, %second ]
  %r = phi ptr [ %b1, %first ], [ @text, %second ]
  %at = phi i16 [ 0, %first ], [ 5, %second ]
  %s = call fastcc i8 @sum(ptr %p, i8 %n)
  %v = load i8, ptr %r
  %o = getelementptr i8, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4)), i16 %at
  store volatile i8 %s, ptr addrspace(4) %o
  %o1 = getelementptr i8, ptr addrspace(4) %o, i16 1
  store volatile i8 %v, ptr addrspace(4) %o1
  br label %loop

loop:                                             ; a select in a loop, whose result goes around
  %i = phi i16 [ 0, %merge ], [ %i.next, %loop ]
  %acc = phi i8 [ %n, %merge ], [ %acc.next, %loop ]
  %odd = trunc i16 %i to i1
  %c = select i1 %odd, ptr @text, ptr %b
  %y = load i8, ptr %c
  %acc.next = add i8 %acc, %y
  %i.next = add i16 %i, 1
  %again = icmp ne i16 %i.next, 3
  %o2 = getelementptr i8, ptr addrspace(4) %o, i16 2
  store volatile i8 %y, ptr addrspace(4) %o2
  br i1 %again, label %loop, label %last

last:
  %o3 = getelementptr i8, ptr addrspace(4) %o, i16 3
  store volatile i8 %acc.next, ptr addrspace(4) %o3
  %t = call fastcc i8 @sum(ptr @table, i8 3)
  %o4 = getelementptr i8, ptr addrspace(4) %o, i16 4
  store volatile i8 %t, ptr addrspace(4) %o4
  ret void
}
