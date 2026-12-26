; Written by corpus/ops.py --write. Each two bytes are the checksum of the results of one function. To find the
; operation that is wrong, run corpus/ops.py with its name.
; RUN: => 3f 16 fa db ff 7f ff 7f ff 7f
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
@side = internal addrspace(4) global i8 0
@in = internal addrspace(4) global [256 x i8] c"\CE\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\EA\01\0B\74\BE\C3\CD\FF\FF\FF\FF\FF\FF\FF\FF\FF\DA\39\00\80\80\00\02\01\FF\FF\FF\FF\FF\FF\FF\FF\36\FF\00\80\38\3B\B6\FF\FF\FF\FF\FF\FF\FF\FF\FF\01\80\81\43\FF\FF\FF\FF\80\80\00\80\FF\FF\FF\FF\5F\89\BE\52\C2\B1\32\BA\42\FC\AD\FF\FF\FF\FF\FF\40\00\00\00\00\00\00\00\FF\FF\FF\FF\FF\FF\FF\FF\7F\FF\00\00\FF\FF\FF\FF\00\00\00\00\6F\0A\00\00\F3\FC\FF\FF\00\00\00\80\FF\FF\FF\FF\FF\FF\FF\FF\DA\DA\A3\D5\C9\AC\80\2C\DB\81\40\00\00\00\00\00\00\00\D8\FF\00\00\00\00\FF\FF\FF\FF\FF\FF\FF\FF\8B\02\7F\80\00\00\00\00\FF\FF\FF\FF\FF\FF\FF\FF\63\24\56\10\01\00\00\00\E6\FF\FF\FF\FF\FF\FF\FF\F5\FF\00\00\01\00\7F\FF\00\00\00\00\00\00\00\00\5D\04\63\99\8A\32\4C\70\4E\3A\63\DB\FF\FF\FF\FF\FF\31\00\00\00\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF"
@tmp = internal addrspace(4) global [2 x i8] zeroinitializer

@hash = internal addrspace(4) global i16 0
@pos = internal addrspace(4) global i16 0

; Calls %f for the rows of the table that %rows has a bit for. Writes a checksum of the %n bytes that each call leaves
; in @tmp.
define internal void @each(ptr %f, i16 %n, i16 %rows) noinline {
  store i16 0, ptr addrspace(4) @hash
  br label %l
l:
  %i = phi i16 [0, %0], [%i2, %next]
  %left = phi i16 [%rows, %0], [%left2, %next]
  %bit = and i16 %left, 1
  %use = icmp ne i16 %bit, 0
  br i1 %use, label %go, label %next
go:
  %p = getelementptr i8, ptr addrspace(4) @in, i16 %i
  call void %f(ptr addrspace(4) %p)
  br label %b
b:
  %k = phi i16 [0, %go], [%k2, %b]
  %q = getelementptr i8, ptr addrspace(4) @tmp, i16 %k
  %v = load i8, ptr addrspace(4) %q
  %h = load i16, ptr addrspace(4) @hash
  %up = shl i16 %h, 1
  %top = lshr i16 %h, 15
  %rot = or i16 %up, %top
  %word = zext i8 %v to i16
  %h2 = add i16 %rot, %word
  store i16 %h2, ptr addrspace(4) @hash
  %k2 = add i16 %k, 1
  %last = icmp eq i16 %k2, %n
  br i1 %last, label %next, label %b
next:
  %i2 = add i16 %i, 16
  %left2 = lshr i16 %left, 1
  %end = icmp eq i16 %left2, 0
  br i1 %end, label %d, label %l
d:
  %sum = load i16, ptr addrspace(4) @hash
  %at = load i16, ptr addrspace(4) @pos
  %o = getelementptr i8, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4)), i16 %at
  store i16 %sum, ptr addrspace(4) %o, align 1
  %at2 = add i16 %at, 2
  store i16 %at2, ptr addrspace(4) @pos
  ret void
}

; switch.sparse switch.dense
define internal void @switch.0(ptr addrspace(4) %in) noinline {
%a = load i8, ptr addrspace(4) %in, align 1
br label %e.0
e.0:
switch i8 %a, label %d.0 [i8 0, label %x0.0 i8 1, label %x1.0 i8 5, label %x2.0 i8 100, label %x3.0 i8 -1, label %x4.0 i8 -128, label %x5.0]
x0.0:
br label %d.0
x1.0:
br label %d.0
x2.0:
br label %d.0
x3.0:
br label %d.0
x4.0:
br label %d.0
x5.0:
br label %d.0
d.0:
%r.0 = phi i8 [99, %e.0], [0, %x0.0], [7, %x1.0], [14, %x2.0], [21, %x3.0], [5, %x4.0], [12, %x5.0]
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
br label %e.1
e.1:
switch i8 %a, label %d.1 [i8 0, label %x0.1 i8 1, label %x1.1 i8 2, label %x2.1 i8 3, label %x3.1 i8 4, label %x4.1 i8 5, label %x5.1 i8 6, label %x6.1 i8 7, label %x7.1 i8 8, label %x8.1 i8 9, label %x9.1 i8 10, label %x10.1 i8 11, label %x11.1]
x0.1:
br label %d.1
x1.1:
br label %d.1
x2.1:
br label %d.1
x3.1:
br label %d.1
x4.1:
br label %d.1
x5.1:
br label %d.1
x6.1:
br label %d.1
x7.1:
br label %d.1
x8.1:
br label %d.1
x9.1:
br label %d.1
x10.1:
br label %d.1
x11.1:
br label %d.1
d.1:
%r.1 = phi i8 [99, %e.1], [0, %x0.1], [7, %x1.1], [14, %x2.1], [21, %x3.1], [5, %x4.1], [12, %x5.1], [19, %x6.1], [3, %x7.1], [10, %x8.1], [17, %x9.1], [1, %x10.1], [8, %x11.1]
store i8 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
ret void
}

; switch.sparse switch.dense
define internal void @switch.1(ptr addrspace(4) %in) noinline {
%a = load i16, ptr addrspace(4) %in, align 1
br label %e.0
e.0:
switch i16 %a, label %d.0 [i16 0, label %x0.0 i16 1, label %x1.0 i16 5, label %x2.0 i16 100, label %x3.0 i16 -1, label %x4.0 i16 -128, label %x5.0]
x0.0:
br label %d.0
x1.0:
br label %d.0
x2.0:
br label %d.0
x3.0:
br label %d.0
x4.0:
br label %d.0
x5.0:
br label %d.0
d.0:
%r.0 = phi i8 [99, %e.0], [0, %x0.0], [7, %x1.0], [14, %x2.0], [21, %x3.0], [5, %x4.0], [12, %x5.0]
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
br label %e.1
e.1:
switch i16 %a, label %d.1 [i16 0, label %x0.1 i16 1, label %x1.1 i16 2, label %x2.1 i16 3, label %x3.1 i16 4, label %x4.1 i16 5, label %x5.1 i16 6, label %x6.1 i16 7, label %x7.1 i16 8, label %x8.1 i16 9, label %x9.1 i16 10, label %x10.1 i16 11, label %x11.1]
x0.1:
br label %d.1
x1.1:
br label %d.1
x2.1:
br label %d.1
x3.1:
br label %d.1
x4.1:
br label %d.1
x5.1:
br label %d.1
x6.1:
br label %d.1
x7.1:
br label %d.1
x8.1:
br label %d.1
x9.1:
br label %d.1
x10.1:
br label %d.1
x11.1:
br label %d.1
d.1:
%r.1 = phi i8 [99, %e.1], [0, %x0.1], [7, %x1.1], [14, %x2.1], [21, %x3.1], [5, %x4.1], [12, %x5.1], [19, %x6.1], [3, %x7.1], [10, %x8.1], [17, %x9.1], [1, %x10.1], [8, %x11.1]
store i8 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
ret void
}

; switch.sparse switch.dense
define internal void @switch.2(ptr addrspace(4) %in) noinline {
%a = load i32, ptr addrspace(4) %in, align 1
br label %e.0
e.0:
switch i32 %a, label %d.0 [i32 0, label %x0.0 i32 1, label %x1.0 i32 5, label %x2.0 i32 100, label %x3.0 i32 -1, label %x4.0 i32 -128, label %x5.0]
x0.0:
br label %d.0
x1.0:
br label %d.0
x2.0:
br label %d.0
x3.0:
br label %d.0
x4.0:
br label %d.0
x5.0:
br label %d.0
d.0:
%r.0 = phi i8 [99, %e.0], [0, %x0.0], [7, %x1.0], [14, %x2.0], [21, %x3.0], [5, %x4.0], [12, %x5.0]
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
br label %e.1
e.1:
switch i32 %a, label %d.1 [i32 0, label %x0.1 i32 1, label %x1.1 i32 2, label %x2.1 i32 3, label %x3.1 i32 4, label %x4.1 i32 5, label %x5.1 i32 6, label %x6.1 i32 7, label %x7.1 i32 8, label %x8.1 i32 9, label %x9.1 i32 10, label %x10.1 i32 11, label %x11.1]
x0.1:
br label %d.1
x1.1:
br label %d.1
x2.1:
br label %d.1
x3.1:
br label %d.1
x4.1:
br label %d.1
x5.1:
br label %d.1
x6.1:
br label %d.1
x7.1:
br label %d.1
x8.1:
br label %d.1
x9.1:
br label %d.1
x10.1:
br label %d.1
x11.1:
br label %d.1
d.1:
%r.1 = phi i8 [99, %e.1], [0, %x0.1], [7, %x1.1], [14, %x2.1], [21, %x3.1], [5, %x4.1], [12, %x5.1], [19, %x6.1], [3, %x7.1], [10, %x8.1], [17, %x9.1], [1, %x10.1], [8, %x11.1]
store i8 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
ret void
}

; switch.sparse switch.dense
define internal void @switch.3(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
br label %e.0
e.0:
switch i64 %a, label %d.0 [i64 0, label %x0.0 i64 1, label %x1.0 i64 5, label %x2.0 i64 100, label %x3.0 i64 -1, label %x4.0 i64 -128, label %x5.0]
x0.0:
br label %d.0
x1.0:
br label %d.0
x2.0:
br label %d.0
x3.0:
br label %d.0
x4.0:
br label %d.0
x5.0:
br label %d.0
d.0:
%r.0 = phi i8 [99, %e.0], [0, %x0.0], [7, %x1.0], [14, %x2.0], [21, %x3.0], [5, %x4.0], [12, %x5.0]
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
br label %e.1
e.1:
switch i64 %a, label %d.1 [i64 0, label %x0.1 i64 1, label %x1.1 i64 2, label %x2.1 i64 3, label %x3.1 i64 4, label %x4.1 i64 5, label %x5.1 i64 6, label %x6.1 i64 7, label %x7.1 i64 8, label %x8.1 i64 9, label %x9.1 i64 10, label %x10.1 i64 11, label %x11.1]
x0.1:
br label %d.1
x1.1:
br label %d.1
x2.1:
br label %d.1
x3.1:
br label %d.1
x4.1:
br label %d.1
x5.1:
br label %d.1
x6.1:
br label %d.1
x7.1:
br label %d.1
x8.1:
br label %d.1
x9.1:
br label %d.1
x10.1:
br label %d.1
x11.1:
br label %d.1
d.1:
%r.1 = phi i8 [99, %e.1], [0, %x0.1], [7, %x1.1], [14, %x2.1], [21, %x3.1], [5, %x4.1], [12, %x5.1], [19, %x6.1], [3, %x7.1], [10, %x8.1], [17, %x9.1], [1, %x10.1], [8, %x11.1]
store i8 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
ret void
}

; switch.sparse switch.dense
define internal void @switch.4(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
br label %e.0
e.0:
switch i128 %a, label %d.0 [i128 0, label %x0.0 i128 1, label %x1.0 i128 5, label %x2.0 i128 100, label %x3.0 i128 -1, label %x4.0 i128 -128, label %x5.0]
x0.0:
br label %d.0
x1.0:
br label %d.0
x2.0:
br label %d.0
x3.0:
br label %d.0
x4.0:
br label %d.0
x5.0:
br label %d.0
d.0:
%r.0 = phi i8 [99, %e.0], [0, %x0.0], [7, %x1.0], [14, %x2.0], [21, %x3.0], [5, %x4.0], [12, %x5.0]
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
br label %e.1
e.1:
switch i128 %a, label %d.1 [i128 0, label %x0.1 i128 1, label %x1.1 i128 2, label %x2.1 i128 3, label %x3.1 i128 4, label %x4.1 i128 5, label %x5.1 i128 6, label %x6.1 i128 7, label %x7.1 i128 8, label %x8.1 i128 9, label %x9.1 i128 10, label %x10.1 i128 11, label %x11.1]
x0.1:
br label %d.1
x1.1:
br label %d.1
x2.1:
br label %d.1
x3.1:
br label %d.1
x4.1:
br label %d.1
x5.1:
br label %d.1
x6.1:
br label %d.1
x7.1:
br label %d.1
x8.1:
br label %d.1
x9.1:
br label %d.1
x10.1:
br label %d.1
x11.1:
br label %d.1
d.1:
%r.1 = phi i8 [99, %e.1], [0, %x0.1], [7, %x1.1], [14, %x2.1], [21, %x3.1], [5, %x4.1], [12, %x5.1], [19, %x6.1], [3, %x7.1], [10, %x8.1], [17, %x9.1], [1, %x10.1], [8, %x11.1]
store i8 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
ret void
}

define void @run_tests() {
  store i16 0, ptr addrspace(4) @pos
  call void @each(ptr @switch.0, i16 2, i16 65535)
  call void @each(ptr @switch.1, i16 2, i16 65535)
  call void @each(ptr @switch.2, i16 2, i16 65535)
  call void @each(ptr @switch.3, i16 2, i16 65535)
  call void @each(ptr @switch.4, i16 2, i16 65535)
  ret void
}
