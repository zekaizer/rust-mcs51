; Written by corpus/ops.py --write. Each two bytes are the checksum of the results of one function. To find the
; operation that is wrong, run corpus/ops.py with its name.
; RUN: => b8 19 9c 04 a1 32 19 b0 f3 61 7e 5a d3 30 da 83
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
@side = internal addrspace(4) global i8 0
@in = internal addrspace(4) global [512 x i8] c"\F7\C1\E0\9B\63\C2\19\CF\D9\FD\FF\FF\FF\FF\FF\FF\F6\C1\E0\9B\63\C2\19\CF\D9\FD\FF\FF\FF\FF\FF\FF\08\00\00\00\00\00\00\00\FF\FF\FF\FF\FF\FF\FF\FF\D1\79\69\09\1D\1F\EE\30\E8\50\FF\8A\47\03\00\00\80\00\10\10\FF\FF\FF\FF\80\80\00\80\E0\5F\14\01\33\BD\01\00\00\00\00\00\00\00\00\00\00\00\00\80\54\62\D8\47\3B\4F\C7\47\A9\FD\FF\FF\FF\FF\FF\FF\0A\00\00\00\00\00\00\00\FE\7F\FF\FF\10\FF\FF\FF\A8\B9\73\BA\68\CE\C5\06\FF\FF\FF\FF\FF\FF\FF\FF\A8\B9\73\BA\68\CE\C5\06\FF\FF\FF\FF\FF\FF\FF\FF\33\BD\FA\03\00\00\00\00\7F\00\00\00\FF\FF\FF\FF\75\C9\FC\FF\00\00\00\00\00\00\00\00\00\00\00\00\EF\CF\AA\CB\FA\38\0E\67\CB\E5\9F\D9\7A\1B\00\00\F0\CF\AA\CB\FA\38\0E\67\CB\E5\9F\D9\7A\1B\00\00\1F\CD\DF\9F\02\01\00\00\FF\FF\FF\FF\FF\FF\FF\FF\1F\CD\DF\9F\02\01\00\00\FF\FF\FF\FF\FF\FF\FF\FF\A9\FF\00\00\00\00\00\80\00\00\00\00\00\00\00\80\07\79\0A\C3\9D\50\00\00\00\00\00\00\00\00\00\80\01\00\00\00\02\94\00\80\00\00\00\00\00\00\00\80\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\80\0F\90\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\CD\18\38\64\50\84\D8\E2\A6\2F\71\3E\F2\FF\FF\FF\52\C4\65\FC\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\52\C5\65\FC\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\0D\F7\00\80\00\00\00\80\46\A6\A1\56\19\10\00\10\0D\F7\00\80\00\00\00\80\46\A6\A1\56\19\10\00\10\FF\80\00\00\FF\FF\FF\FF\00\00\00\00\00\00\00\00\27\BD\B4\16\EE\7C\89\BF\82\FC\FE\FF\FF\FF\FF\FF\00\80\30\FD\00\00\00\80\FF\FF\FF\FF\FF\FF\FF\FF\35\9C\A0\92\3E\68\B9\92\FF\FF\FF\FF\FF\FF\FF\FF\6A\F4\85\BC\5D\EE\0B\C5\52\33\60\C8\F5\FF\FF\FF\E7\87\06\4F\D5\AF\50\94\81\BB\14\00\00\00\00\00"
@tmp = internal addrspace(4) global [38 x i8] zeroinitializer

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
  %i2 = add i16 %i, 32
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

; icmp.eq mask.eq icmp.ne mask.ne icmp.ult mask.ult icmp.ule mask.ule icmp.ugt mask.ugt icmp.uge mask.uge icmp.slt mask.slt icmp.sle mask.sle icmp.sgt mask.sgt icmp.sge mask.sge ucmp scmp
define internal void @compare.0(ptr addrspace(4) %in) noinline {
%a = load i1, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i1, ptr addrspace(4) %p1, align 1
%c1.0 = icmp eq i1 %a, %b
%r.0 = zext i1 %c1.0 to i8
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%c1.1 = icmp eq i1 %a, %b
%r.1 = sext i1 %c1.1 to i16
store i16 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%c1.2 = icmp ne i1 %a, %b
%r.2 = zext i1 %c1.2 to i8
store i8 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 3), align 1
%c1.3 = icmp ne i1 %a, %b
%r.3 = sext i1 %c1.3 to i16
store i16 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
%c1.4 = icmp ult i1 %a, %b
%r.4 = zext i1 %c1.4 to i8
store i8 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 6), align 1
%c1.5 = icmp ult i1 %a, %b
%r.5 = sext i1 %c1.5 to i16
store i16 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 7), align 1
%c1.6 = icmp ule i1 %a, %b
%r.6 = zext i1 %c1.6 to i8
store i8 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 9), align 1
%c1.7 = icmp ule i1 %a, %b
%r.7 = sext i1 %c1.7 to i16
store i16 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 10), align 1
%c1.8 = icmp ugt i1 %a, %b
%r.8 = zext i1 %c1.8 to i8
store i8 %r.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 12), align 1
%c1.9 = icmp ugt i1 %a, %b
%r.9 = sext i1 %c1.9 to i16
store i16 %r.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 13), align 1
%c1.10 = icmp uge i1 %a, %b
%r.10 = zext i1 %c1.10 to i8
store i8 %r.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 15), align 1
%c1.11 = icmp uge i1 %a, %b
%r.11 = sext i1 %c1.11 to i16
store i16 %r.11, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%c1.12 = icmp slt i1 %a, %b
%r.12 = zext i1 %c1.12 to i8
store i8 %r.12, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 18), align 1
%c1.13 = icmp slt i1 %a, %b
%r.13 = sext i1 %c1.13 to i16
store i16 %r.13, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 19), align 1
%c1.14 = icmp sle i1 %a, %b
%r.14 = zext i1 %c1.14 to i8
store i8 %r.14, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 21), align 1
%c1.15 = icmp sle i1 %a, %b
%r.15 = sext i1 %c1.15 to i16
store i16 %r.15, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 22), align 1
%c1.16 = icmp sgt i1 %a, %b
%r.16 = zext i1 %c1.16 to i8
store i8 %r.16, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
%c1.17 = icmp sgt i1 %a, %b
%r.17 = sext i1 %c1.17 to i16
store i16 %r.17, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 25), align 1
%c1.18 = icmp sge i1 %a, %b
%r.18 = zext i1 %c1.18 to i8
store i8 %r.18, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 27), align 1
%c1.19 = icmp sge i1 %a, %b
%r.19 = sext i1 %c1.19 to i16
store i16 %r.19, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 28), align 1
%r.20 = call i8 @llvm.ucmp.i8.i1(i1 %a, i1 %b)
store i8 %r.20, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 30), align 1
%r.21 = call i8 @llvm.scmp.i8.i1(i1 %a, i1 %b)
store i8 %r.21, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 31), align 1
ret void
}

; icmp.eq mask.eq icmp.ne mask.ne icmp.ult mask.ult icmp.ule mask.ule icmp.ugt mask.ugt icmp.uge mask.uge icmp.slt mask.slt icmp.sle mask.sle icmp.sgt mask.sgt icmp.sge mask.sge ucmp scmp
define internal void @compare.1(ptr addrspace(4) %in) noinline {
%a = load i8, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i8, ptr addrspace(4) %p1, align 1
%c1.0 = icmp eq i8 %a, %b
%r.0 = zext i1 %c1.0 to i8
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%c1.1 = icmp eq i8 %a, 0
%r.1 = zext i1 %c1.1 to i8
store i8 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%c1.2 = icmp eq i8 %a, -1
%r.2 = zext i1 %c1.2 to i8
store i8 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 2), align 1
%c1.3 = icmp eq i8 %a, %b
%r.3 = sext i1 %c1.3 to i16
store i16 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 3), align 1
%c1.4 = icmp ne i8 %a, %b
%r.4 = zext i1 %c1.4 to i8
store i8 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 5), align 1
%c1.5 = icmp ne i8 %a, %b
%r.5 = sext i1 %c1.5 to i16
store i16 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 6), align 1
%c1.6 = icmp ult i8 %a, %b
%r.6 = zext i1 %c1.6 to i8
store i8 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%c1.7 = icmp ult i8 %a, 0
%r.7 = zext i1 %c1.7 to i8
store i8 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 9), align 1
%c1.8 = icmp ult i8 %a, -1
%r.8 = zext i1 %c1.8 to i8
store i8 %r.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 10), align 1
%c1.9 = icmp ult i8 %a, %b
%r.9 = sext i1 %c1.9 to i16
store i16 %r.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 11), align 1
%c1.10 = icmp ule i8 %a, %b
%r.10 = zext i1 %c1.10 to i8
store i8 %r.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 13), align 1
%c1.11 = icmp ule i8 %a, %b
%r.11 = sext i1 %c1.11 to i16
store i16 %r.11, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 14), align 1
%c1.12 = icmp ugt i8 %a, %b
%r.12 = zext i1 %c1.12 to i8
store i8 %r.12, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%c1.13 = icmp ugt i8 %a, %b
%r.13 = sext i1 %c1.13 to i16
store i16 %r.13, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 17), align 1
%c1.14 = icmp uge i8 %a, %b
%r.14 = zext i1 %c1.14 to i8
store i8 %r.14, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 19), align 1
%c1.15 = icmp uge i8 %a, %b
%r.15 = sext i1 %c1.15 to i16
store i16 %r.15, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 20), align 1
%c1.16 = icmp slt i8 %a, %b
%r.16 = zext i1 %c1.16 to i8
store i8 %r.16, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 22), align 1
%c1.17 = icmp slt i8 %a, %b
%r.17 = sext i1 %c1.17 to i16
store i16 %r.17, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 23), align 1
%c1.18 = icmp sle i8 %a, %b
%r.18 = zext i1 %c1.18 to i8
store i8 %r.18, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 25), align 1
%c1.19 = icmp sle i8 %a, %b
%r.19 = sext i1 %c1.19 to i16
store i16 %r.19, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 26), align 1
%c1.20 = icmp sgt i8 %a, %b
%r.20 = zext i1 %c1.20 to i8
store i8 %r.20, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 28), align 1
%c1.21 = icmp sgt i8 %a, 0
%r.21 = zext i1 %c1.21 to i8
store i8 %r.21, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 29), align 1
%c1.22 = icmp sgt i8 %a, -1
%r.22 = zext i1 %c1.22 to i8
store i8 %r.22, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 30), align 1
%c1.23 = icmp sgt i8 %a, %b
%r.23 = sext i1 %c1.23 to i16
store i16 %r.23, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 31), align 1
%c1.24 = icmp sge i8 %a, %b
%r.24 = zext i1 %c1.24 to i8
store i8 %r.24, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 33), align 1
%c1.25 = icmp sge i8 %a, %b
%r.25 = sext i1 %c1.25 to i16
store i16 %r.25, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 34), align 1
%r.26 = call i8 @llvm.ucmp.i8.i8(i8 %a, i8 %b)
store i8 %r.26, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 36), align 1
%r.27 = call i8 @llvm.scmp.i8.i8(i8 %a, i8 %b)
store i8 %r.27, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 37), align 1
ret void
}

; icmp.eq mask.eq icmp.ne mask.ne icmp.ult mask.ult icmp.ule mask.ule icmp.ugt mask.ugt icmp.uge mask.uge icmp.slt mask.slt icmp.sle mask.sle icmp.sgt mask.sgt icmp.sge mask.sge ucmp scmp
define internal void @compare.2(ptr addrspace(4) %in) noinline {
%a = load i16, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i16, ptr addrspace(4) %p1, align 1
%c1.0 = icmp eq i16 %a, %b
%r.0 = zext i1 %c1.0 to i8
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%c1.1 = icmp eq i16 %a, 0
%r.1 = zext i1 %c1.1 to i8
store i8 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%c1.2 = icmp eq i16 %a, -1
%r.2 = zext i1 %c1.2 to i8
store i8 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 2), align 1
%c1.3 = icmp eq i16 %a, %b
%r.3 = sext i1 %c1.3 to i16
store i16 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 3), align 1
%c1.4 = icmp ne i16 %a, %b
%r.4 = zext i1 %c1.4 to i8
store i8 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 5), align 1
%c1.5 = icmp ne i16 %a, %b
%r.5 = sext i1 %c1.5 to i16
store i16 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 6), align 1
%c1.6 = icmp ult i16 %a, %b
%r.6 = zext i1 %c1.6 to i8
store i8 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%c1.7 = icmp ult i16 %a, 0
%r.7 = zext i1 %c1.7 to i8
store i8 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 9), align 1
%c1.8 = icmp ult i16 %a, -1
%r.8 = zext i1 %c1.8 to i8
store i8 %r.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 10), align 1
%c1.9 = icmp ult i16 %a, %b
%r.9 = sext i1 %c1.9 to i16
store i16 %r.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 11), align 1
%c1.10 = icmp ule i16 %a, %b
%r.10 = zext i1 %c1.10 to i8
store i8 %r.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 13), align 1
%c1.11 = icmp ule i16 %a, %b
%r.11 = sext i1 %c1.11 to i16
store i16 %r.11, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 14), align 1
%c1.12 = icmp ugt i16 %a, %b
%r.12 = zext i1 %c1.12 to i8
store i8 %r.12, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%c1.13 = icmp ugt i16 %a, %b
%r.13 = sext i1 %c1.13 to i16
store i16 %r.13, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 17), align 1
%c1.14 = icmp uge i16 %a, %b
%r.14 = zext i1 %c1.14 to i8
store i8 %r.14, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 19), align 1
%c1.15 = icmp uge i16 %a, %b
%r.15 = sext i1 %c1.15 to i16
store i16 %r.15, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 20), align 1
%c1.16 = icmp slt i16 %a, %b
%r.16 = zext i1 %c1.16 to i8
store i8 %r.16, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 22), align 1
%c1.17 = icmp slt i16 %a, %b
%r.17 = sext i1 %c1.17 to i16
store i16 %r.17, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 23), align 1
%c1.18 = icmp sle i16 %a, %b
%r.18 = zext i1 %c1.18 to i8
store i8 %r.18, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 25), align 1
%c1.19 = icmp sle i16 %a, %b
%r.19 = sext i1 %c1.19 to i16
store i16 %r.19, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 26), align 1
%c1.20 = icmp sgt i16 %a, %b
%r.20 = zext i1 %c1.20 to i8
store i8 %r.20, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 28), align 1
%c1.21 = icmp sgt i16 %a, 0
%r.21 = zext i1 %c1.21 to i8
store i8 %r.21, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 29), align 1
%c1.22 = icmp sgt i16 %a, -1
%r.22 = zext i1 %c1.22 to i8
store i8 %r.22, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 30), align 1
%c1.23 = icmp sgt i16 %a, %b
%r.23 = sext i1 %c1.23 to i16
store i16 %r.23, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 31), align 1
%c1.24 = icmp sge i16 %a, %b
%r.24 = zext i1 %c1.24 to i8
store i8 %r.24, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 33), align 1
%c1.25 = icmp sge i16 %a, %b
%r.25 = sext i1 %c1.25 to i16
store i16 %r.25, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 34), align 1
%r.26 = call i8 @llvm.ucmp.i8.i16(i16 %a, i16 %b)
store i8 %r.26, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 36), align 1
%r.27 = call i8 @llvm.scmp.i8.i16(i16 %a, i16 %b)
store i8 %r.27, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 37), align 1
ret void
}

; icmp.eq mask.eq icmp.ne mask.ne icmp.ult mask.ult icmp.ule mask.ule icmp.ugt mask.ugt icmp.uge mask.uge icmp.slt mask.slt icmp.sle mask.sle icmp.sgt mask.sgt icmp.sge mask.sge ucmp scmp
define internal void @compare.3(ptr addrspace(4) %in) noinline {
%a = load i32, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i32, ptr addrspace(4) %p1, align 1
%c1.0 = icmp eq i32 %a, %b
%r.0 = zext i1 %c1.0 to i8
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%c1.1 = icmp eq i32 %a, 0
%r.1 = zext i1 %c1.1 to i8
store i8 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%c1.2 = icmp eq i32 %a, -1
%r.2 = zext i1 %c1.2 to i8
store i8 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 2), align 1
%c1.3 = icmp eq i32 %a, %b
%r.3 = sext i1 %c1.3 to i16
store i16 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 3), align 1
%c1.4 = icmp ne i32 %a, %b
%r.4 = zext i1 %c1.4 to i8
store i8 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 5), align 1
%c1.5 = icmp ne i32 %a, %b
%r.5 = sext i1 %c1.5 to i16
store i16 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 6), align 1
%c1.6 = icmp ult i32 %a, %b
%r.6 = zext i1 %c1.6 to i8
store i8 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%c1.7 = icmp ult i32 %a, 0
%r.7 = zext i1 %c1.7 to i8
store i8 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 9), align 1
%c1.8 = icmp ult i32 %a, -1
%r.8 = zext i1 %c1.8 to i8
store i8 %r.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 10), align 1
%c1.9 = icmp ult i32 %a, %b
%r.9 = sext i1 %c1.9 to i16
store i16 %r.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 11), align 1
%c1.10 = icmp ule i32 %a, %b
%r.10 = zext i1 %c1.10 to i8
store i8 %r.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 13), align 1
%c1.11 = icmp ule i32 %a, %b
%r.11 = sext i1 %c1.11 to i16
store i16 %r.11, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 14), align 1
%c1.12 = icmp ugt i32 %a, %b
%r.12 = zext i1 %c1.12 to i8
store i8 %r.12, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%c1.13 = icmp ugt i32 %a, %b
%r.13 = sext i1 %c1.13 to i16
store i16 %r.13, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 17), align 1
%c1.14 = icmp uge i32 %a, %b
%r.14 = zext i1 %c1.14 to i8
store i8 %r.14, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 19), align 1
%c1.15 = icmp uge i32 %a, %b
%r.15 = sext i1 %c1.15 to i16
store i16 %r.15, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 20), align 1
%c1.16 = icmp slt i32 %a, %b
%r.16 = zext i1 %c1.16 to i8
store i8 %r.16, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 22), align 1
%c1.17 = icmp slt i32 %a, %b
%r.17 = sext i1 %c1.17 to i16
store i16 %r.17, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 23), align 1
%c1.18 = icmp sle i32 %a, %b
%r.18 = zext i1 %c1.18 to i8
store i8 %r.18, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 25), align 1
%c1.19 = icmp sle i32 %a, %b
%r.19 = sext i1 %c1.19 to i16
store i16 %r.19, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 26), align 1
%c1.20 = icmp sgt i32 %a, %b
%r.20 = zext i1 %c1.20 to i8
store i8 %r.20, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 28), align 1
%c1.21 = icmp sgt i32 %a, 0
%r.21 = zext i1 %c1.21 to i8
store i8 %r.21, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 29), align 1
%c1.22 = icmp sgt i32 %a, -1
%r.22 = zext i1 %c1.22 to i8
store i8 %r.22, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 30), align 1
%c1.23 = icmp sgt i32 %a, %b
%r.23 = sext i1 %c1.23 to i16
store i16 %r.23, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 31), align 1
%c1.24 = icmp sge i32 %a, %b
%r.24 = zext i1 %c1.24 to i8
store i8 %r.24, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 33), align 1
%c1.25 = icmp sge i32 %a, %b
%r.25 = sext i1 %c1.25 to i16
store i16 %r.25, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 34), align 1
%r.26 = call i8 @llvm.ucmp.i8.i32(i32 %a, i32 %b)
store i8 %r.26, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 36), align 1
%r.27 = call i8 @llvm.scmp.i8.i32(i32 %a, i32 %b)
store i8 %r.27, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 37), align 1
ret void
}

; icmp.eq mask.eq icmp.ne mask.ne icmp.ult mask.ult icmp.ule mask.ule icmp.ugt mask.ugt icmp.uge mask.uge icmp.slt mask.slt icmp.sle mask.sle icmp.sgt mask.sgt
define internal void @compare.4(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i64, ptr addrspace(4) %p1, align 1
%c1.0 = icmp eq i64 %a, %b
%r.0 = zext i1 %c1.0 to i8
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%c1.1 = icmp eq i64 %a, 0
%r.1 = zext i1 %c1.1 to i8
store i8 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%c1.2 = icmp eq i64 %a, -1
%r.2 = zext i1 %c1.2 to i8
store i8 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 2), align 1
%c1.3 = icmp eq i64 %a, %b
%r.3 = sext i1 %c1.3 to i16
store i16 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 3), align 1
%c1.4 = icmp ne i64 %a, %b
%r.4 = zext i1 %c1.4 to i8
store i8 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 5), align 1
%c1.5 = icmp ne i64 %a, %b
%r.5 = sext i1 %c1.5 to i16
store i16 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 6), align 1
%c1.6 = icmp ult i64 %a, %b
%r.6 = zext i1 %c1.6 to i8
store i8 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%c1.7 = icmp ult i64 %a, 0
%r.7 = zext i1 %c1.7 to i8
store i8 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 9), align 1
%c1.8 = icmp ult i64 %a, -1
%r.8 = zext i1 %c1.8 to i8
store i8 %r.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 10), align 1
%c1.9 = icmp ult i64 %a, %b
%r.9 = sext i1 %c1.9 to i16
store i16 %r.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 11), align 1
%c1.10 = icmp ule i64 %a, %b
%r.10 = zext i1 %c1.10 to i8
store i8 %r.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 13), align 1
%c1.11 = icmp ule i64 %a, %b
%r.11 = sext i1 %c1.11 to i16
store i16 %r.11, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 14), align 1
%c1.12 = icmp ugt i64 %a, %b
%r.12 = zext i1 %c1.12 to i8
store i8 %r.12, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%c1.13 = icmp ugt i64 %a, %b
%r.13 = sext i1 %c1.13 to i16
store i16 %r.13, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 17), align 1
%c1.14 = icmp uge i64 %a, %b
%r.14 = zext i1 %c1.14 to i8
store i8 %r.14, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 19), align 1
%c1.15 = icmp uge i64 %a, %b
%r.15 = sext i1 %c1.15 to i16
store i16 %r.15, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 20), align 1
%c1.16 = icmp slt i64 %a, %b
%r.16 = zext i1 %c1.16 to i8
store i8 %r.16, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 22), align 1
%c1.17 = icmp slt i64 %a, %b
%r.17 = sext i1 %c1.17 to i16
store i16 %r.17, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 23), align 1
%c1.18 = icmp sle i64 %a, %b
%r.18 = zext i1 %c1.18 to i8
store i8 %r.18, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 25), align 1
%c1.19 = icmp sle i64 %a, %b
%r.19 = sext i1 %c1.19 to i16
store i16 %r.19, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 26), align 1
%c1.20 = icmp sgt i64 %a, %b
%r.20 = zext i1 %c1.20 to i8
store i8 %r.20, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 28), align 1
%c1.21 = icmp sgt i64 %a, 0
%r.21 = zext i1 %c1.21 to i8
store i8 %r.21, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 29), align 1
%c1.22 = icmp sgt i64 %a, -1
%r.22 = zext i1 %c1.22 to i8
store i8 %r.22, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 30), align 1
%c1.23 = icmp sgt i64 %a, %b
%r.23 = sext i1 %c1.23 to i16
store i16 %r.23, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 31), align 1
ret void
}

; icmp.eq mask.eq icmp.ne mask.ne icmp.ult mask.ult icmp.ule mask.ule icmp.ugt mask.ugt icmp.uge mask.uge icmp.slt mask.slt icmp.sle mask.sle icmp.sgt mask.sgt
define internal void @compare.5(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%c1.0 = icmp eq i128 %a, %b
%r.0 = zext i1 %c1.0 to i8
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%c1.1 = icmp eq i128 %a, 0
%r.1 = zext i1 %c1.1 to i8
store i8 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%c1.2 = icmp eq i128 %a, -1
%r.2 = zext i1 %c1.2 to i8
store i8 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 2), align 1
%c1.3 = icmp eq i128 %a, %b
%r.3 = sext i1 %c1.3 to i16
store i16 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 3), align 1
%c1.4 = icmp ne i128 %a, %b
%r.4 = zext i1 %c1.4 to i8
store i8 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 5), align 1
%c1.5 = icmp ne i128 %a, %b
%r.5 = sext i1 %c1.5 to i16
store i16 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 6), align 1
%c1.6 = icmp ult i128 %a, %b
%r.6 = zext i1 %c1.6 to i8
store i8 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%c1.7 = icmp ult i128 %a, 0
%r.7 = zext i1 %c1.7 to i8
store i8 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 9), align 1
%c1.8 = icmp ult i128 %a, -1
%r.8 = zext i1 %c1.8 to i8
store i8 %r.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 10), align 1
%c1.9 = icmp ult i128 %a, %b
%r.9 = sext i1 %c1.9 to i16
store i16 %r.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 11), align 1
%c1.10 = icmp ule i128 %a, %b
%r.10 = zext i1 %c1.10 to i8
store i8 %r.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 13), align 1
%c1.11 = icmp ule i128 %a, %b
%r.11 = sext i1 %c1.11 to i16
store i16 %r.11, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 14), align 1
%c1.12 = icmp ugt i128 %a, %b
%r.12 = zext i1 %c1.12 to i8
store i8 %r.12, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%c1.13 = icmp ugt i128 %a, %b
%r.13 = sext i1 %c1.13 to i16
store i16 %r.13, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 17), align 1
%c1.14 = icmp uge i128 %a, %b
%r.14 = zext i1 %c1.14 to i8
store i8 %r.14, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 19), align 1
%c1.15 = icmp uge i128 %a, %b
%r.15 = sext i1 %c1.15 to i16
store i16 %r.15, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 20), align 1
%c1.16 = icmp slt i128 %a, %b
%r.16 = zext i1 %c1.16 to i8
store i8 %r.16, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 22), align 1
%c1.17 = icmp slt i128 %a, %b
%r.17 = sext i1 %c1.17 to i16
store i16 %r.17, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 23), align 1
%c1.18 = icmp sle i128 %a, %b
%r.18 = zext i1 %c1.18 to i8
store i8 %r.18, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 25), align 1
%c1.19 = icmp sle i128 %a, %b
%r.19 = sext i1 %c1.19 to i16
store i16 %r.19, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 26), align 1
%c1.20 = icmp sgt i128 %a, %b
%r.20 = zext i1 %c1.20 to i8
store i8 %r.20, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 28), align 1
%c1.21 = icmp sgt i128 %a, 0
%r.21 = zext i1 %c1.21 to i8
store i8 %r.21, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 29), align 1
%c1.22 = icmp sgt i128 %a, -1
%r.22 = zext i1 %c1.22 to i8
store i8 %r.22, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 30), align 1
%c1.23 = icmp sgt i128 %a, %b
%r.23 = sext i1 %c1.23 to i16
store i16 %r.23, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 31), align 1
ret void
}

; icmp.sge mask.sge ucmp scmp
define internal void @compare.6(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i64, ptr addrspace(4) %p1, align 1
%c1.0 = icmp sge i64 %a, %b
%r.0 = zext i1 %c1.0 to i8
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%c1.1 = icmp sge i64 %a, %b
%r.1 = sext i1 %c1.1 to i16
store i16 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%r.2 = call i8 @llvm.ucmp.i8.i64(i64 %a, i64 %b)
store i8 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 3), align 1
%r.3 = call i8 @llvm.scmp.i8.i64(i64 %a, i64 %b)
store i8 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
ret void
}

; icmp.sge mask.sge ucmp scmp
define internal void @compare.7(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%c1.0 = icmp sge i128 %a, %b
%r.0 = zext i1 %c1.0 to i8
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%c1.1 = icmp sge i128 %a, %b
%r.1 = sext i1 %c1.1 to i16
store i16 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%r.2 = call i8 @llvm.ucmp.i8.i128(i128 %a, i128 %b)
store i8 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 3), align 1
%r.3 = call i8 @llvm.scmp.i8.i128(i128 %a, i128 %b)
store i8 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
ret void
}

define void @run_tests() {
  store i16 0, ptr addrspace(4) @pos
  call void @each(ptr @compare.0, i16 32, i16 65535)
  call void @each(ptr @compare.1, i16 38, i16 65535)
  call void @each(ptr @compare.2, i16 38, i16 65535)
  call void @each(ptr @compare.3, i16 38, i16 65535)
  call void @each(ptr @compare.4, i16 33, i16 65535)
  call void @each(ptr @compare.5, i16 33, i16 65535)
  call void @each(ptr @compare.6, i16 5, i16 65535)
  call void @each(ptr @compare.7, i16 5, i16 65535)
  ret void
}
