; Written by corpus/ops.py --write. Each two bytes are the checksum of the results of one function. To find the
; operation that is wrong, run corpus/ops.py with its name.
; RUN: => 30 43 52 db 01 ad 8d d0 e4 88 68 68 1d 4e d8 39 f6 51 37 06 70 cf 5d d0 9e 24 08 e5 01 7a 42 4e c0 2a 53 68 8b bc
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
@side = internal addrspace(4) global i8 0
@in = internal addrspace(4) global [768 x i8] c"\80\00\FF\FF\68\FD\80\FF\00\00\00\00\00\00\00\00\6B\00\FF\FF\FF\FF\FF\FF\00\00\00\00\00\00\00\00\FF\80\02\9F\00\00\00\80\FF\FF\FF\FF\FF\FF\FF\FF\95\6B\10\91\0E\AA\E7\07\53\C0\48\4E\FC\FF\FF\FF\2E\53\17\15\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\2E\53\17\15\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\00\00\00\00\C3\FF\00\80\00\00\00\80\D0\EF\FF\80\FF\01\00\80\FC\00\00\00\00\00\00\00\03\00\00\00\00\00\00\80\FF\FF\FF\FF\FF\FF\FF\FF\17\3F\02\00\00\00\00\00\4C\5D\83\25\00\00\00\80\51\FF\00\80\FF\FF\00\80\00\00\00\00\00\00\00\00\51\FF\00\80\FF\FF\00\80\00\00\00\00\00\00\00\00\80\80\00\80\00\00\00\80\00\00\00\00\00\00\00\00\C0\AF\FF\FF\00\00\00\00\FF\80\00\80\10\FF\7F\FF\2A\43\E2\91\42\4E\A8\E5\BD\17\73\FD\FF\FF\FF\FF\04\E9\DF\3E\00\00\00\00\FF\FF\FF\FF\FF\FF\FF\FF\03\E9\DF\3E\00\00\00\00\FF\FF\FF\FF\FF\FF\FF\FF\04\E9\DF\3E\00\00\00\00\FF\FF\FF\FF\FF\FF\FF\FF\D4\89\99\34\7D\D0\4E\DA\5B\C0\FF\FF\FF\FF\FF\FF\F1\38\D5\C9\02\00\00\00\00\00\00\00\00\00\00\00\25\2C\1F\68\79\BB\20\F9\6C\BD\EA\00\00\00\00\00\CA\B3\47\FF\19\14\68\A8\4B\3D\19\F8\D1\59\17\E5\92\BF\B7\00\00\00\00\00\FF\FF\FF\FF\FF\FF\FF\FF\93\BF\B7\00\00\00\00\00\FF\FF\FF\FF\FF\FF\FF\FF\E6\FF\FF\FF\FF\FF\FF\FF\00\00\00\00\00\00\00\80\E6\FF\FF\FF\FF\FF\FF\FF\00\00\00\00\00\00\00\80\00\00\FF\FF\01\00\FF\00\00\00\00\00\00\00\00\80\22\8A\B1\A9\C0\57\8B\F4\E9\28\EB\2D\60\50\C6\00\22\8A\B1\A9\C0\57\8B\F4\E9\28\EB\2D\60\50\C6\00\23\8A\B1\A9\C0\57\8B\F4\E9\28\EB\2D\60\50\C6\00\71\CA\E0\82\7B\13\F4\3F\03\00\00\00\00\00\00\00\01\FF\12\00\45\00\FF\00\01\10\FF\80\00\00\00\80\FF\80\7F\FF\00\00\00\80\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\00\80\00\00\00\00\FF\FF\FF\FF\FF\FF\FF\FF\97\89\C9\73\DB\FB\86\0F\11\6E\0A\70\29\13\00\00\8F\88\4B\66\22\07\8C\EF\D7\EF\CF\40\30\00\00\00\3D\0E\00\00\00\00\00\00\01\FF\66\00\FF\FF\FF\FF\FF\80\00\80\EF\FF\FF\00\FF\FF\FF\FF\FF\FF\FF\FF\FE\80\00\80\EF\FF\FF\00\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\1F\FD\0C\07\00\00\00\00\00\00\00\00\80\80\00\00\00\00\00\00\FF\7F\00\80\00\00\00\00\FF\02\FF\FF\00\00\00\00\00\00\00\00\00\00\00\80\25\E6\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\3A\C0\F6\FF\00\80\00\80\00\00\00\00\00\00\00\80\7F\00\FF\FF\00\00\00\00\00\FF\00\80\00\00\00\00\2D\18\00\00\00\00\00\00\F8\FF\FF\FF\00\80\00\00\91\32\9D\61\4C\A5\72\D5\B9\13\17\1D\23\10\68\FF\92\32\9D\61\4C\A5\72\D5\B9\13\17\1D\23\10\68\FF"
@tmp = internal addrspace(4) global [80 x i8] zeroinitializer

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
  %i2 = add i16 %i, 48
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

; select.eq branch.eq select.ne branch.ne select.ult branch.ult select.ule branch.ule select.ugt branch.ugt select.uge branch.uge select.slt branch.slt select.sle branch.sle select.sgt branch.sgt select.sge branch.sge
define internal void @select.0(ptr addrspace(4) %in) noinline {
%a = load i1, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i1, ptr addrspace(4) %p1, align 1
%p2 = getelementptr i8, ptr addrspace(4) %in, i16 32
%c = load i1, ptr addrspace(4) %p2, align 1
%c1.0 = icmp eq i1 %a, %b
%r.0 = select i1 %c1.0, i1 %c, i1 %b
store i1 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
br label %e.1
e.1:
%c1.1 = icmp eq i1 %a, %b
br i1 %c1.1, label %t.1, label %f.1
t.1:
store volatile i8 7, ptr addrspace(4) @side
br label %j.1
f.1:
br label %j.1
j.1:
%r.1 = phi i1 [%a, %t.1], [%b, %f.1]
store i1 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%c1.2 = icmp ne i1 %a, %b
%r.2 = select i1 %c1.2, i1 %c, i1 %b
store i1 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 2), align 1
br label %e.3
e.3:
%c1.3 = icmp ne i1 %a, %b
br i1 %c1.3, label %t.3, label %f.3
t.3:
store volatile i8 7, ptr addrspace(4) @side
br label %j.3
f.3:
br label %j.3
j.3:
%r.3 = phi i1 [%a, %t.3], [%b, %f.3]
store i1 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 3), align 1
%c1.4 = icmp ult i1 %a, %b
%r.4 = select i1 %c1.4, i1 %c, i1 %b
store i1 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
br label %e.5
e.5:
%c1.5 = icmp ult i1 %a, %b
br i1 %c1.5, label %t.5, label %f.5
t.5:
store volatile i8 7, ptr addrspace(4) @side
br label %j.5
f.5:
br label %j.5
j.5:
%r.5 = phi i1 [%a, %t.5], [%b, %f.5]
store i1 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 5), align 1
%c1.6 = icmp ule i1 %a, %b
%r.6 = select i1 %c1.6, i1 %c, i1 %b
store i1 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 6), align 1
br label %e.7
e.7:
%c1.7 = icmp ule i1 %a, %b
br i1 %c1.7, label %t.7, label %f.7
t.7:
store volatile i8 7, ptr addrspace(4) @side
br label %j.7
f.7:
br label %j.7
j.7:
%r.7 = phi i1 [%a, %t.7], [%b, %f.7]
store i1 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 7), align 1
%c1.8 = icmp ugt i1 %a, %b
%r.8 = select i1 %c1.8, i1 %c, i1 %b
store i1 %r.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
br label %e.9
e.9:
%c1.9 = icmp ugt i1 %a, %b
br i1 %c1.9, label %t.9, label %f.9
t.9:
store volatile i8 7, ptr addrspace(4) @side
br label %j.9
f.9:
br label %j.9
j.9:
%r.9 = phi i1 [%a, %t.9], [%b, %f.9]
store i1 %r.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 9), align 1
%c1.10 = icmp uge i1 %a, %b
%r.10 = select i1 %c1.10, i1 %c, i1 %b
store i1 %r.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 10), align 1
br label %e.11
e.11:
%c1.11 = icmp uge i1 %a, %b
br i1 %c1.11, label %t.11, label %f.11
t.11:
store volatile i8 7, ptr addrspace(4) @side
br label %j.11
f.11:
br label %j.11
j.11:
%r.11 = phi i1 [%a, %t.11], [%b, %f.11]
store i1 %r.11, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 11), align 1
%c1.12 = icmp slt i1 %a, %b
%r.12 = select i1 %c1.12, i1 %c, i1 %b
store i1 %r.12, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 12), align 1
br label %e.13
e.13:
%c1.13 = icmp slt i1 %a, %b
br i1 %c1.13, label %t.13, label %f.13
t.13:
store volatile i8 7, ptr addrspace(4) @side
br label %j.13
f.13:
br label %j.13
j.13:
%r.13 = phi i1 [%a, %t.13], [%b, %f.13]
store i1 %r.13, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 13), align 1
%c1.14 = icmp sle i1 %a, %b
%r.14 = select i1 %c1.14, i1 %c, i1 %b
store i1 %r.14, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 14), align 1
br label %e.15
e.15:
%c1.15 = icmp sle i1 %a, %b
br i1 %c1.15, label %t.15, label %f.15
t.15:
store volatile i8 7, ptr addrspace(4) @side
br label %j.15
f.15:
br label %j.15
j.15:
%r.15 = phi i1 [%a, %t.15], [%b, %f.15]
store i1 %r.15, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 15), align 1
%c1.16 = icmp sgt i1 %a, %b
%r.16 = select i1 %c1.16, i1 %c, i1 %b
store i1 %r.16, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
br label %e.17
e.17:
%c1.17 = icmp sgt i1 %a, %b
br i1 %c1.17, label %t.17, label %f.17
t.17:
store volatile i8 7, ptr addrspace(4) @side
br label %j.17
f.17:
br label %j.17
j.17:
%r.17 = phi i1 [%a, %t.17], [%b, %f.17]
store i1 %r.17, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 17), align 1
%c1.18 = icmp sge i1 %a, %b
%r.18 = select i1 %c1.18, i1 %c, i1 %b
store i1 %r.18, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 18), align 1
br label %e.19
e.19:
%c1.19 = icmp sge i1 %a, %b
br i1 %c1.19, label %t.19, label %f.19
t.19:
store volatile i8 7, ptr addrspace(4) @side
br label %j.19
f.19:
br label %j.19
j.19:
%r.19 = phi i1 [%a, %t.19], [%b, %f.19]
store i1 %r.19, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 19), align 1
ret void
}

; select.eq branch.eq select.ne branch.ne select.ult branch.ult select.ule branch.ule select.ugt branch.ugt select.uge branch.uge select.slt branch.slt select.sle branch.sle select.sgt branch.sgt select.sge branch.sge
define internal void @select.1(ptr addrspace(4) %in) noinline {
%a = load i8, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i8, ptr addrspace(4) %p1, align 1
%p2 = getelementptr i8, ptr addrspace(4) %in, i16 32
%c = load i8, ptr addrspace(4) %p2, align 1
%c1.0 = icmp eq i8 %a, %b
%r.0 = select i1 %c1.0, i8 %c, i8 %b
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
br label %e.1
e.1:
%c1.1 = icmp eq i8 %a, %b
br i1 %c1.1, label %t.1, label %f.1
t.1:
store volatile i8 7, ptr addrspace(4) @side
br label %j.1
f.1:
br label %j.1
j.1:
%r.1 = phi i8 [%a, %t.1], [%b, %f.1]
store i8 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%c1.2 = icmp ne i8 %a, %b
%r.2 = select i1 %c1.2, i8 %c, i8 %b
store i8 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 2), align 1
br label %e.3
e.3:
%c1.3 = icmp ne i8 %a, %b
br i1 %c1.3, label %t.3, label %f.3
t.3:
store volatile i8 7, ptr addrspace(4) @side
br label %j.3
f.3:
br label %j.3
j.3:
%r.3 = phi i8 [%a, %t.3], [%b, %f.3]
store i8 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 3), align 1
%c1.4 = icmp ult i8 %a, %b
%r.4 = select i1 %c1.4, i8 %c, i8 %b
store i8 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
br label %e.5
e.5:
%c1.5 = icmp ult i8 %a, %b
br i1 %c1.5, label %t.5, label %f.5
t.5:
store volatile i8 7, ptr addrspace(4) @side
br label %j.5
f.5:
br label %j.5
j.5:
%r.5 = phi i8 [%a, %t.5], [%b, %f.5]
store i8 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 5), align 1
%c1.6 = icmp ule i8 %a, %b
%r.6 = select i1 %c1.6, i8 %c, i8 %b
store i8 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 6), align 1
br label %e.7
e.7:
%c1.7 = icmp ule i8 %a, %b
br i1 %c1.7, label %t.7, label %f.7
t.7:
store volatile i8 7, ptr addrspace(4) @side
br label %j.7
f.7:
br label %j.7
j.7:
%r.7 = phi i8 [%a, %t.7], [%b, %f.7]
store i8 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 7), align 1
%c1.8 = icmp ugt i8 %a, %b
%r.8 = select i1 %c1.8, i8 %c, i8 %b
store i8 %r.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
br label %e.9
e.9:
%c1.9 = icmp ugt i8 %a, %b
br i1 %c1.9, label %t.9, label %f.9
t.9:
store volatile i8 7, ptr addrspace(4) @side
br label %j.9
f.9:
br label %j.9
j.9:
%r.9 = phi i8 [%a, %t.9], [%b, %f.9]
store i8 %r.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 9), align 1
%c1.10 = icmp uge i8 %a, %b
%r.10 = select i1 %c1.10, i8 %c, i8 %b
store i8 %r.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 10), align 1
br label %e.11
e.11:
%c1.11 = icmp uge i8 %a, %b
br i1 %c1.11, label %t.11, label %f.11
t.11:
store volatile i8 7, ptr addrspace(4) @side
br label %j.11
f.11:
br label %j.11
j.11:
%r.11 = phi i8 [%a, %t.11], [%b, %f.11]
store i8 %r.11, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 11), align 1
%c1.12 = icmp slt i8 %a, %b
%r.12 = select i1 %c1.12, i8 %c, i8 %b
store i8 %r.12, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 12), align 1
br label %e.13
e.13:
%c1.13 = icmp slt i8 %a, %b
br i1 %c1.13, label %t.13, label %f.13
t.13:
store volatile i8 7, ptr addrspace(4) @side
br label %j.13
f.13:
br label %j.13
j.13:
%r.13 = phi i8 [%a, %t.13], [%b, %f.13]
store i8 %r.13, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 13), align 1
%c1.14 = icmp sle i8 %a, %b
%r.14 = select i1 %c1.14, i8 %c, i8 %b
store i8 %r.14, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 14), align 1
br label %e.15
e.15:
%c1.15 = icmp sle i8 %a, %b
br i1 %c1.15, label %t.15, label %f.15
t.15:
store volatile i8 7, ptr addrspace(4) @side
br label %j.15
f.15:
br label %j.15
j.15:
%r.15 = phi i8 [%a, %t.15], [%b, %f.15]
store i8 %r.15, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 15), align 1
%c1.16 = icmp sgt i8 %a, %b
%r.16 = select i1 %c1.16, i8 %c, i8 %b
store i8 %r.16, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
br label %e.17
e.17:
%c1.17 = icmp sgt i8 %a, %b
br i1 %c1.17, label %t.17, label %f.17
t.17:
store volatile i8 7, ptr addrspace(4) @side
br label %j.17
f.17:
br label %j.17
j.17:
%r.17 = phi i8 [%a, %t.17], [%b, %f.17]
store i8 %r.17, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 17), align 1
%c1.18 = icmp sge i8 %a, %b
%r.18 = select i1 %c1.18, i8 %c, i8 %b
store i8 %r.18, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 18), align 1
br label %e.19
e.19:
%c1.19 = icmp sge i8 %a, %b
br i1 %c1.19, label %t.19, label %f.19
t.19:
store volatile i8 7, ptr addrspace(4) @side
br label %j.19
f.19:
br label %j.19
j.19:
%r.19 = phi i8 [%a, %t.19], [%b, %f.19]
store i8 %r.19, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 19), align 1
ret void
}

; select.eq branch.eq select.ne branch.ne select.ult branch.ult select.ule branch.ule select.ugt branch.ugt select.uge branch.uge select.slt branch.slt select.sle branch.sle select.sgt branch.sgt select.sge branch.sge
define internal void @select.2(ptr addrspace(4) %in) noinline {
%a = load i16, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i16, ptr addrspace(4) %p1, align 1
%p2 = getelementptr i8, ptr addrspace(4) %in, i16 32
%c = load i16, ptr addrspace(4) %p2, align 1
%c1.0 = icmp eq i16 %a, %b
%r.0 = select i1 %c1.0, i16 %c, i16 %b
store i16 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
br label %e.1
e.1:
%c1.1 = icmp eq i16 %a, %b
br i1 %c1.1, label %t.1, label %f.1
t.1:
store volatile i8 7, ptr addrspace(4) @side
br label %j.1
f.1:
br label %j.1
j.1:
%r.1 = phi i16 [%a, %t.1], [%b, %f.1]
store i16 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 2), align 1
%c1.2 = icmp ne i16 %a, %b
%r.2 = select i1 %c1.2, i16 %c, i16 %b
store i16 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
br label %e.3
e.3:
%c1.3 = icmp ne i16 %a, %b
br i1 %c1.3, label %t.3, label %f.3
t.3:
store volatile i8 7, ptr addrspace(4) @side
br label %j.3
f.3:
br label %j.3
j.3:
%r.3 = phi i16 [%a, %t.3], [%b, %f.3]
store i16 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 6), align 1
%c1.4 = icmp ult i16 %a, %b
%r.4 = select i1 %c1.4, i16 %c, i16 %b
store i16 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
br label %e.5
e.5:
%c1.5 = icmp ult i16 %a, %b
br i1 %c1.5, label %t.5, label %f.5
t.5:
store volatile i8 7, ptr addrspace(4) @side
br label %j.5
f.5:
br label %j.5
j.5:
%r.5 = phi i16 [%a, %t.5], [%b, %f.5]
store i16 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 10), align 1
%c1.6 = icmp ule i16 %a, %b
%r.6 = select i1 %c1.6, i16 %c, i16 %b
store i16 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 12), align 1
br label %e.7
e.7:
%c1.7 = icmp ule i16 %a, %b
br i1 %c1.7, label %t.7, label %f.7
t.7:
store volatile i8 7, ptr addrspace(4) @side
br label %j.7
f.7:
br label %j.7
j.7:
%r.7 = phi i16 [%a, %t.7], [%b, %f.7]
store i16 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 14), align 1
%c1.8 = icmp ugt i16 %a, %b
%r.8 = select i1 %c1.8, i16 %c, i16 %b
store i16 %r.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
br label %e.9
e.9:
%c1.9 = icmp ugt i16 %a, %b
br i1 %c1.9, label %t.9, label %f.9
t.9:
store volatile i8 7, ptr addrspace(4) @side
br label %j.9
f.9:
br label %j.9
j.9:
%r.9 = phi i16 [%a, %t.9], [%b, %f.9]
store i16 %r.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 18), align 1
%c1.10 = icmp uge i16 %a, %b
%r.10 = select i1 %c1.10, i16 %c, i16 %b
store i16 %r.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 20), align 1
br label %e.11
e.11:
%c1.11 = icmp uge i16 %a, %b
br i1 %c1.11, label %t.11, label %f.11
t.11:
store volatile i8 7, ptr addrspace(4) @side
br label %j.11
f.11:
br label %j.11
j.11:
%r.11 = phi i16 [%a, %t.11], [%b, %f.11]
store i16 %r.11, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 22), align 1
%c1.12 = icmp slt i16 %a, %b
%r.12 = select i1 %c1.12, i16 %c, i16 %b
store i16 %r.12, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
br label %e.13
e.13:
%c1.13 = icmp slt i16 %a, %b
br i1 %c1.13, label %t.13, label %f.13
t.13:
store volatile i8 7, ptr addrspace(4) @side
br label %j.13
f.13:
br label %j.13
j.13:
%r.13 = phi i16 [%a, %t.13], [%b, %f.13]
store i16 %r.13, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 26), align 1
%c1.14 = icmp sle i16 %a, %b
%r.14 = select i1 %c1.14, i16 %c, i16 %b
store i16 %r.14, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 28), align 1
br label %e.15
e.15:
%c1.15 = icmp sle i16 %a, %b
br i1 %c1.15, label %t.15, label %f.15
t.15:
store volatile i8 7, ptr addrspace(4) @side
br label %j.15
f.15:
br label %j.15
j.15:
%r.15 = phi i16 [%a, %t.15], [%b, %f.15]
store i16 %r.15, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 30), align 1
%c1.16 = icmp sgt i16 %a, %b
%r.16 = select i1 %c1.16, i16 %c, i16 %b
store i16 %r.16, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 32), align 1
br label %e.17
e.17:
%c1.17 = icmp sgt i16 %a, %b
br i1 %c1.17, label %t.17, label %f.17
t.17:
store volatile i8 7, ptr addrspace(4) @side
br label %j.17
f.17:
br label %j.17
j.17:
%r.17 = phi i16 [%a, %t.17], [%b, %f.17]
store i16 %r.17, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 34), align 1
%c1.18 = icmp sge i16 %a, %b
%r.18 = select i1 %c1.18, i16 %c, i16 %b
store i16 %r.18, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 36), align 1
br label %e.19
e.19:
%c1.19 = icmp sge i16 %a, %b
br i1 %c1.19, label %t.19, label %f.19
t.19:
store volatile i8 7, ptr addrspace(4) @side
br label %j.19
f.19:
br label %j.19
j.19:
%r.19 = phi i16 [%a, %t.19], [%b, %f.19]
store i16 %r.19, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 38), align 1
ret void
}

; select.eq branch.eq select.ne branch.ne select.ult branch.ult select.ule branch.ule select.ugt branch.ugt select.uge branch.uge select.slt branch.slt select.sle branch.sle select.sgt branch.sgt select.sge branch.sge
define internal void @select.3(ptr addrspace(4) %in) noinline {
%a = load i32, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i32, ptr addrspace(4) %p1, align 1
%p2 = getelementptr i8, ptr addrspace(4) %in, i16 32
%c = load i32, ptr addrspace(4) %p2, align 1
%c1.0 = icmp eq i32 %a, %b
%r.0 = select i1 %c1.0, i32 %c, i32 %b
store i32 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
br label %e.1
e.1:
%c1.1 = icmp eq i32 %a, %b
br i1 %c1.1, label %t.1, label %f.1
t.1:
store volatile i8 7, ptr addrspace(4) @side
br label %j.1
f.1:
br label %j.1
j.1:
%r.1 = phi i32 [%a, %t.1], [%b, %f.1]
store i32 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
%c1.2 = icmp ne i32 %a, %b
%r.2 = select i1 %c1.2, i32 %c, i32 %b
store i32 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
br label %e.3
e.3:
%c1.3 = icmp ne i32 %a, %b
br i1 %c1.3, label %t.3, label %f.3
t.3:
store volatile i8 7, ptr addrspace(4) @side
br label %j.3
f.3:
br label %j.3
j.3:
%r.3 = phi i32 [%a, %t.3], [%b, %f.3]
store i32 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 12), align 1
%c1.4 = icmp ult i32 %a, %b
%r.4 = select i1 %c1.4, i32 %c, i32 %b
store i32 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
br label %e.5
e.5:
%c1.5 = icmp ult i32 %a, %b
br i1 %c1.5, label %t.5, label %f.5
t.5:
store volatile i8 7, ptr addrspace(4) @side
br label %j.5
f.5:
br label %j.5
j.5:
%r.5 = phi i32 [%a, %t.5], [%b, %f.5]
store i32 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 20), align 1
%c1.6 = icmp ule i32 %a, %b
%r.6 = select i1 %c1.6, i32 %c, i32 %b
store i32 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
br label %e.7
e.7:
%c1.7 = icmp ule i32 %a, %b
br i1 %c1.7, label %t.7, label %f.7
t.7:
store volatile i8 7, ptr addrspace(4) @side
br label %j.7
f.7:
br label %j.7
j.7:
%r.7 = phi i32 [%a, %t.7], [%b, %f.7]
store i32 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 28), align 1
%c1.8 = icmp ugt i32 %a, %b
%r.8 = select i1 %c1.8, i32 %c, i32 %b
store i32 %r.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 32), align 1
br label %e.9
e.9:
%c1.9 = icmp ugt i32 %a, %b
br i1 %c1.9, label %t.9, label %f.9
t.9:
store volatile i8 7, ptr addrspace(4) @side
br label %j.9
f.9:
br label %j.9
j.9:
%r.9 = phi i32 [%a, %t.9], [%b, %f.9]
store i32 %r.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 36), align 1
%c1.10 = icmp uge i32 %a, %b
%r.10 = select i1 %c1.10, i32 %c, i32 %b
store i32 %r.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 40), align 1
br label %e.11
e.11:
%c1.11 = icmp uge i32 %a, %b
br i1 %c1.11, label %t.11, label %f.11
t.11:
store volatile i8 7, ptr addrspace(4) @side
br label %j.11
f.11:
br label %j.11
j.11:
%r.11 = phi i32 [%a, %t.11], [%b, %f.11]
store i32 %r.11, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 44), align 1
%c1.12 = icmp slt i32 %a, %b
%r.12 = select i1 %c1.12, i32 %c, i32 %b
store i32 %r.12, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 48), align 1
br label %e.13
e.13:
%c1.13 = icmp slt i32 %a, %b
br i1 %c1.13, label %t.13, label %f.13
t.13:
store volatile i8 7, ptr addrspace(4) @side
br label %j.13
f.13:
br label %j.13
j.13:
%r.13 = phi i32 [%a, %t.13], [%b, %f.13]
store i32 %r.13, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 52), align 1
%c1.14 = icmp sle i32 %a, %b
%r.14 = select i1 %c1.14, i32 %c, i32 %b
store i32 %r.14, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 56), align 1
br label %e.15
e.15:
%c1.15 = icmp sle i32 %a, %b
br i1 %c1.15, label %t.15, label %f.15
t.15:
store volatile i8 7, ptr addrspace(4) @side
br label %j.15
f.15:
br label %j.15
j.15:
%r.15 = phi i32 [%a, %t.15], [%b, %f.15]
store i32 %r.15, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 60), align 1
%c1.16 = icmp sgt i32 %a, %b
%r.16 = select i1 %c1.16, i32 %c, i32 %b
store i32 %r.16, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 64), align 1
br label %e.17
e.17:
%c1.17 = icmp sgt i32 %a, %b
br i1 %c1.17, label %t.17, label %f.17
t.17:
store volatile i8 7, ptr addrspace(4) @side
br label %j.17
f.17:
br label %j.17
j.17:
%r.17 = phi i32 [%a, %t.17], [%b, %f.17]
store i32 %r.17, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 68), align 1
%c1.18 = icmp sge i32 %a, %b
%r.18 = select i1 %c1.18, i32 %c, i32 %b
store i32 %r.18, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 72), align 1
br label %e.19
e.19:
%c1.19 = icmp sge i32 %a, %b
br i1 %c1.19, label %t.19, label %f.19
t.19:
store volatile i8 7, ptr addrspace(4) @side
br label %j.19
f.19:
br label %j.19
j.19:
%r.19 = phi i32 [%a, %t.19], [%b, %f.19]
store i32 %r.19, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 76), align 1
ret void
}

; select.eq branch.eq select.ne branch.ne
define internal void @select.4(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i64, ptr addrspace(4) %p1, align 1
%p2 = getelementptr i8, ptr addrspace(4) %in, i16 32
%c = load i64, ptr addrspace(4) %p2, align 1
%c1.0 = icmp eq i64 %a, %b
%r.0 = select i1 %c1.0, i64 %c, i64 %b
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
br label %e.1
e.1:
%c1.1 = icmp eq i64 %a, %b
br i1 %c1.1, label %t.1, label %f.1
t.1:
store volatile i8 7, ptr addrspace(4) @side
br label %j.1
f.1:
br label %j.1
j.1:
%r.1 = phi i64 [%a, %t.1], [%b, %f.1]
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%c1.2 = icmp ne i64 %a, %b
%r.2 = select i1 %c1.2, i64 %c, i64 %b
store i64 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
br label %e.3
e.3:
%c1.3 = icmp ne i64 %a, %b
br i1 %c1.3, label %t.3, label %f.3
t.3:
store volatile i8 7, ptr addrspace(4) @side
br label %j.3
f.3:
br label %j.3
j.3:
%r.3 = phi i64 [%a, %t.3], [%b, %f.3]
store i64 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
ret void
}

; select.eq branch.eq
define internal void @select.5(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%p2 = getelementptr i8, ptr addrspace(4) %in, i16 32
%c = load i128, ptr addrspace(4) %p2, align 1
%c1.0 = icmp eq i128 %a, %b
%r.0 = select i1 %c1.0, i128 %c, i128 %b
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
br label %e.1
e.1:
%c1.1 = icmp eq i128 %a, %b
br i1 %c1.1, label %t.1, label %f.1
t.1:
store volatile i8 7, ptr addrspace(4) @side
br label %j.1
f.1:
br label %j.1
j.1:
%r.1 = phi i128 [%a, %t.1], [%b, %f.1]
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; select.ne branch.ne
define internal void @select.6(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%p2 = getelementptr i8, ptr addrspace(4) %in, i16 32
%c = load i128, ptr addrspace(4) %p2, align 1
%c1.0 = icmp ne i128 %a, %b
%r.0 = select i1 %c1.0, i128 %c, i128 %b
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
br label %e.1
e.1:
%c1.1 = icmp ne i128 %a, %b
br i1 %c1.1, label %t.1, label %f.1
t.1:
store volatile i8 7, ptr addrspace(4) @side
br label %j.1
f.1:
br label %j.1
j.1:
%r.1 = phi i128 [%a, %t.1], [%b, %f.1]
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; select.ult branch.ult select.ule branch.ule
define internal void @select.7(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i64, ptr addrspace(4) %p1, align 1
%p2 = getelementptr i8, ptr addrspace(4) %in, i16 32
%c = load i64, ptr addrspace(4) %p2, align 1
%c1.0 = icmp ult i64 %a, %b
%r.0 = select i1 %c1.0, i64 %c, i64 %b
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
br label %e.1
e.1:
%c1.1 = icmp ult i64 %a, %b
br i1 %c1.1, label %t.1, label %f.1
t.1:
store volatile i8 7, ptr addrspace(4) @side
br label %j.1
f.1:
br label %j.1
j.1:
%r.1 = phi i64 [%a, %t.1], [%b, %f.1]
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%c1.2 = icmp ule i64 %a, %b
%r.2 = select i1 %c1.2, i64 %c, i64 %b
store i64 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
br label %e.3
e.3:
%c1.3 = icmp ule i64 %a, %b
br i1 %c1.3, label %t.3, label %f.3
t.3:
store volatile i8 7, ptr addrspace(4) @side
br label %j.3
f.3:
br label %j.3
j.3:
%r.3 = phi i64 [%a, %t.3], [%b, %f.3]
store i64 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
ret void
}

; select.ult branch.ult
define internal void @select.8(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%p2 = getelementptr i8, ptr addrspace(4) %in, i16 32
%c = load i128, ptr addrspace(4) %p2, align 1
%c1.0 = icmp ult i128 %a, %b
%r.0 = select i1 %c1.0, i128 %c, i128 %b
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
br label %e.1
e.1:
%c1.1 = icmp ult i128 %a, %b
br i1 %c1.1, label %t.1, label %f.1
t.1:
store volatile i8 7, ptr addrspace(4) @side
br label %j.1
f.1:
br label %j.1
j.1:
%r.1 = phi i128 [%a, %t.1], [%b, %f.1]
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; select.ule branch.ule
define internal void @select.9(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%p2 = getelementptr i8, ptr addrspace(4) %in, i16 32
%c = load i128, ptr addrspace(4) %p2, align 1
%c1.0 = icmp ule i128 %a, %b
%r.0 = select i1 %c1.0, i128 %c, i128 %b
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
br label %e.1
e.1:
%c1.1 = icmp ule i128 %a, %b
br i1 %c1.1, label %t.1, label %f.1
t.1:
store volatile i8 7, ptr addrspace(4) @side
br label %j.1
f.1:
br label %j.1
j.1:
%r.1 = phi i128 [%a, %t.1], [%b, %f.1]
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; select.ugt branch.ugt select.uge branch.uge
define internal void @select.10(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i64, ptr addrspace(4) %p1, align 1
%p2 = getelementptr i8, ptr addrspace(4) %in, i16 32
%c = load i64, ptr addrspace(4) %p2, align 1
%c1.0 = icmp ugt i64 %a, %b
%r.0 = select i1 %c1.0, i64 %c, i64 %b
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
br label %e.1
e.1:
%c1.1 = icmp ugt i64 %a, %b
br i1 %c1.1, label %t.1, label %f.1
t.1:
store volatile i8 7, ptr addrspace(4) @side
br label %j.1
f.1:
br label %j.1
j.1:
%r.1 = phi i64 [%a, %t.1], [%b, %f.1]
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%c1.2 = icmp uge i64 %a, %b
%r.2 = select i1 %c1.2, i64 %c, i64 %b
store i64 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
br label %e.3
e.3:
%c1.3 = icmp uge i64 %a, %b
br i1 %c1.3, label %t.3, label %f.3
t.3:
store volatile i8 7, ptr addrspace(4) @side
br label %j.3
f.3:
br label %j.3
j.3:
%r.3 = phi i64 [%a, %t.3], [%b, %f.3]
store i64 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
ret void
}

; select.ugt branch.ugt
define internal void @select.11(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%p2 = getelementptr i8, ptr addrspace(4) %in, i16 32
%c = load i128, ptr addrspace(4) %p2, align 1
%c1.0 = icmp ugt i128 %a, %b
%r.0 = select i1 %c1.0, i128 %c, i128 %b
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
br label %e.1
e.1:
%c1.1 = icmp ugt i128 %a, %b
br i1 %c1.1, label %t.1, label %f.1
t.1:
store volatile i8 7, ptr addrspace(4) @side
br label %j.1
f.1:
br label %j.1
j.1:
%r.1 = phi i128 [%a, %t.1], [%b, %f.1]
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; select.uge branch.uge
define internal void @select.12(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%p2 = getelementptr i8, ptr addrspace(4) %in, i16 32
%c = load i128, ptr addrspace(4) %p2, align 1
%c1.0 = icmp uge i128 %a, %b
%r.0 = select i1 %c1.0, i128 %c, i128 %b
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
br label %e.1
e.1:
%c1.1 = icmp uge i128 %a, %b
br i1 %c1.1, label %t.1, label %f.1
t.1:
store volatile i8 7, ptr addrspace(4) @side
br label %j.1
f.1:
br label %j.1
j.1:
%r.1 = phi i128 [%a, %t.1], [%b, %f.1]
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; select.slt branch.slt select.sle branch.sle
define internal void @select.13(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i64, ptr addrspace(4) %p1, align 1
%p2 = getelementptr i8, ptr addrspace(4) %in, i16 32
%c = load i64, ptr addrspace(4) %p2, align 1
%c1.0 = icmp slt i64 %a, %b
%r.0 = select i1 %c1.0, i64 %c, i64 %b
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
br label %e.1
e.1:
%c1.1 = icmp slt i64 %a, %b
br i1 %c1.1, label %t.1, label %f.1
t.1:
store volatile i8 7, ptr addrspace(4) @side
br label %j.1
f.1:
br label %j.1
j.1:
%r.1 = phi i64 [%a, %t.1], [%b, %f.1]
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%c1.2 = icmp sle i64 %a, %b
%r.2 = select i1 %c1.2, i64 %c, i64 %b
store i64 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
br label %e.3
e.3:
%c1.3 = icmp sle i64 %a, %b
br i1 %c1.3, label %t.3, label %f.3
t.3:
store volatile i8 7, ptr addrspace(4) @side
br label %j.3
f.3:
br label %j.3
j.3:
%r.3 = phi i64 [%a, %t.3], [%b, %f.3]
store i64 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
ret void
}

; select.slt branch.slt
define internal void @select.14(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%p2 = getelementptr i8, ptr addrspace(4) %in, i16 32
%c = load i128, ptr addrspace(4) %p2, align 1
%c1.0 = icmp slt i128 %a, %b
%r.0 = select i1 %c1.0, i128 %c, i128 %b
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
br label %e.1
e.1:
%c1.1 = icmp slt i128 %a, %b
br i1 %c1.1, label %t.1, label %f.1
t.1:
store volatile i8 7, ptr addrspace(4) @side
br label %j.1
f.1:
br label %j.1
j.1:
%r.1 = phi i128 [%a, %t.1], [%b, %f.1]
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; select.sle branch.sle
define internal void @select.15(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%p2 = getelementptr i8, ptr addrspace(4) %in, i16 32
%c = load i128, ptr addrspace(4) %p2, align 1
%c1.0 = icmp sle i128 %a, %b
%r.0 = select i1 %c1.0, i128 %c, i128 %b
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
br label %e.1
e.1:
%c1.1 = icmp sle i128 %a, %b
br i1 %c1.1, label %t.1, label %f.1
t.1:
store volatile i8 7, ptr addrspace(4) @side
br label %j.1
f.1:
br label %j.1
j.1:
%r.1 = phi i128 [%a, %t.1], [%b, %f.1]
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; select.sgt branch.sgt select.sge branch.sge
define internal void @select.16(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i64, ptr addrspace(4) %p1, align 1
%p2 = getelementptr i8, ptr addrspace(4) %in, i16 32
%c = load i64, ptr addrspace(4) %p2, align 1
%c1.0 = icmp sgt i64 %a, %b
%r.0 = select i1 %c1.0, i64 %c, i64 %b
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
br label %e.1
e.1:
%c1.1 = icmp sgt i64 %a, %b
br i1 %c1.1, label %t.1, label %f.1
t.1:
store volatile i8 7, ptr addrspace(4) @side
br label %j.1
f.1:
br label %j.1
j.1:
%r.1 = phi i64 [%a, %t.1], [%b, %f.1]
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%c1.2 = icmp sge i64 %a, %b
%r.2 = select i1 %c1.2, i64 %c, i64 %b
store i64 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
br label %e.3
e.3:
%c1.3 = icmp sge i64 %a, %b
br i1 %c1.3, label %t.3, label %f.3
t.3:
store volatile i8 7, ptr addrspace(4) @side
br label %j.3
f.3:
br label %j.3
j.3:
%r.3 = phi i64 [%a, %t.3], [%b, %f.3]
store i64 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
ret void
}

; select.sgt branch.sgt
define internal void @select.17(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%p2 = getelementptr i8, ptr addrspace(4) %in, i16 32
%c = load i128, ptr addrspace(4) %p2, align 1
%c1.0 = icmp sgt i128 %a, %b
%r.0 = select i1 %c1.0, i128 %c, i128 %b
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
br label %e.1
e.1:
%c1.1 = icmp sgt i128 %a, %b
br i1 %c1.1, label %t.1, label %f.1
t.1:
store volatile i8 7, ptr addrspace(4) @side
br label %j.1
f.1:
br label %j.1
j.1:
%r.1 = phi i128 [%a, %t.1], [%b, %f.1]
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; select.sge branch.sge
define internal void @select.18(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%p2 = getelementptr i8, ptr addrspace(4) %in, i16 32
%c = load i128, ptr addrspace(4) %p2, align 1
%c1.0 = icmp sge i128 %a, %b
%r.0 = select i1 %c1.0, i128 %c, i128 %b
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
br label %e.1
e.1:
%c1.1 = icmp sge i128 %a, %b
br i1 %c1.1, label %t.1, label %f.1
t.1:
store volatile i8 7, ptr addrspace(4) @side
br label %j.1
f.1:
br label %j.1
j.1:
%r.1 = phi i128 [%a, %t.1], [%b, %f.1]
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

define void @run_tests() {
  store i16 0, ptr addrspace(4) @pos
  call void @each(ptr @select.0, i16 20, i16 65535)
  call void @each(ptr @select.1, i16 20, i16 65535)
  call void @each(ptr @select.2, i16 40, i16 65535)
  call void @each(ptr @select.3, i16 80, i16 65535)
  call void @each(ptr @select.4, i16 32, i16 65535)
  call void @each(ptr @select.5, i16 32, i16 65535)
  call void @each(ptr @select.6, i16 32, i16 65535)
  call void @each(ptr @select.7, i16 32, i16 65535)
  call void @each(ptr @select.8, i16 32, i16 65535)
  call void @each(ptr @select.9, i16 32, i16 65535)
  call void @each(ptr @select.10, i16 32, i16 65535)
  call void @each(ptr @select.11, i16 32, i16 65535)
  call void @each(ptr @select.12, i16 32, i16 65535)
  call void @each(ptr @select.13, i16 32, i16 65535)
  call void @each(ptr @select.14, i16 32, i16 65535)
  call void @each(ptr @select.15, i16 32, i16 65535)
  call void @each(ptr @select.16, i16 32, i16 65535)
  call void @each(ptr @select.17, i16 32, i16 65535)
  call void @each(ptr @select.18, i16 32, i16 65535)
  ret void
}
