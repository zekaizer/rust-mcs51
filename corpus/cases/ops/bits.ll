; Written by corpus/ops.py --write. Each two bytes are the checksum of the results of one function. To find the
; operation that is wrong, run corpus/ops.py with its name.
; RUN: => 79 e9 2c 4f 82 71 e6 6a 12 7b 75 82 8e 13 04 fc de f3 1b 08 8d 1d 0d 01 99 5e 24 55 3a 20 92 04 16 80 c1 8f cb 5f cb 7f
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
@side = internal addrspace(4) global i8 0
@in = internal addrspace(4) global [512 x i8] c"\71\27\0B\21\11\64\D5\F0\F7\DF\19\00\00\00\00\00\14\FF\FF\FF\00\00\00\80\7F\07\00\00\00\00\00\00\04\00\02\00\F6\FE\FF\FF\00\00\00\00\00\00\00\00\7F\64\AE\8B\A7\A7\F6\A1\1B\59\3F\8B\EA\50\53\21\A2\00\7F\FF\1F\97\26\FE\00\00\00\00\00\00\00\00\97\CD\1F\7C\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\C2\07\EF\1F\00\00\00\00\00\00\00\00\00\00\00\00\C2\07\EF\1F\00\00\00\00\00\00\00\00\00\00\00\00\1E\01\2D\F9\00\00\00\80\00\00\00\00\00\00\00\80\BA\CB\10\00\00\00\00\80\FE\FF\FF\FF\00\00\00\80\01\00\6E\06\86\00\00\00\00\00\00\00\00\00\00\80\02\00\6E\06\86\00\00\00\00\00\00\00\00\00\00\80\AF\E9\F8\F4\FF\FF\FF\FF\00\00\00\00\00\00\00\00\4B\FC\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\10\FF\01\80\FF\FF\FF\FF\00\00\00\00\00\00\00\80\02\80\00\00\5E\06\00\00\00\00\00\00\00\00\00\80\4C\A0\09\40\AB\FB\FE\FF\FF\FF\FF\FF\FF\FF\FF\FF\7F\7F\7B\FF\FF\80\72\FF\FF\FF\FF\FF\FF\FF\FF\FF\7F\02\00\80\C1\FF\FF\FF\00\00\00\00\00\00\00\00\7F\02\00\80\C1\FF\FF\FF\00\00\00\00\00\00\00\00\00\00\00\80\55\01\04\00\9B\92\74\95\13\6B\1A\FD\10\24\FE\FF\00\00\00\00\00\00\00\00\00\00\00\80\D6\10\BE\F0\B8\CA\38\B5\89\41\A6\91\80\FE\FF\FF\A8\FC\00\00\00\00\00\80\70\B3\C7\75\01\00\00\00\2E\19\5E\7D\FA\CE\06\00\FF\FF\FF\FF\FF\FF\FF\FF\F9\00\F7\FF\02\80\FF\FF\00\00\00\00\00\00\00\80\CB\DC\02\00\D4\FF\FF\FF\00\00\00\00\00\00\00\00\10\FF\80\FF\00\00\00\00\FF\FF\FF\FF\FF\FF\FF\FF\01\00\BC\FF\FF\FF\FF\FF\B8\FF\08\00\FD\F9\0C\00\00\80\00\80\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\02\01\80\FF\00\00\00\80\00\00\00\00\00\00\00\00\90\A8\C1\C1\D6\80\0B\00\00\00\00\00\00\00\00\00"
@tmp = internal addrspace(4) global [32 x i8] zeroinitializer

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

; ctpop ctlz cttz smax smin umax umin
define internal void @bits.0(ptr addrspace(4) %in) noinline {
%a = load i1, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i1, ptr addrspace(4) %p1, align 1
%r.0 = call i1 @llvm.ctpop.i1(i1 %a)
store i1 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i1 @llvm.ctlz.i1(i1 %a, i1 false)
store i1 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%r.2 = call i1 @llvm.cttz.i1(i1 %a, i1 false)
store i1 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 2), align 1
%r.3 = call i1 @llvm.smax.i1(i1 %a, i1 %b)
store i1 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 3), align 1
%r.4 = call i1 @llvm.smin.i1(i1 %a, i1 %b)
store i1 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
%r.5 = call i1 @llvm.umax.i1(i1 %a, i1 %b)
store i1 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 5), align 1
%r.6 = call i1 @llvm.umin.i1(i1 %a, i1 %b)
store i1 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 6), align 1
ret void
}

; ctpop ctlz cttz abs smax smin umax umin
define internal void @bits.1(ptr addrspace(4) %in) noinline {
%a = load i8, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i8, ptr addrspace(4) %p1, align 1
%r.0 = call i8 @llvm.ctpop.i8(i8 %a)
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i8 @llvm.ctlz.i8(i8 %a, i1 false)
store i8 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%r.2 = call i8 @llvm.cttz.i8(i8 %a, i1 false)
store i8 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 2), align 1
%r.3 = call i8 @llvm.abs.i8(i8 %a, i1 false)
store i8 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 3), align 1
%r.4 = call i8 @llvm.smax.i8(i8 %a, i8 %b)
store i8 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
%r.5 = call i8 @llvm.smin.i8(i8 %a, i8 %b)
store i8 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 5), align 1
%r.6 = call i8 @llvm.umax.i8(i8 %a, i8 %b)
store i8 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 6), align 1
%r.7 = call i8 @llvm.umin.i8(i8 %a, i8 %b)
store i8 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 7), align 1
ret void
}

; ctpop ctlz cttz abs smax smin umax umin
define internal void @bits.2(ptr addrspace(4) %in) noinline {
%a = load i16, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i16, ptr addrspace(4) %p1, align 1
%r.0 = call i16 @llvm.ctpop.i16(i16 %a)
store i16 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i16 @llvm.ctlz.i16(i16 %a, i1 false)
store i16 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 2), align 1
%r.2 = call i16 @llvm.cttz.i16(i16 %a, i1 false)
store i16 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
%r.3 = call i16 @llvm.abs.i16(i16 %a, i1 false)
store i16 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 6), align 1
%r.4 = call i16 @llvm.smax.i16(i16 %a, i16 %b)
store i16 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.5 = call i16 @llvm.smin.i16(i16 %a, i16 %b)
store i16 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 10), align 1
%r.6 = call i16 @llvm.umax.i16(i16 %a, i16 %b)
store i16 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 12), align 1
%r.7 = call i16 @llvm.umin.i16(i16 %a, i16 %b)
store i16 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 14), align 1
ret void
}

; ctpop ctlz cttz abs smax smin umax umin
define internal void @bits.3(ptr addrspace(4) %in) noinline {
%a = load i32, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i32, ptr addrspace(4) %p1, align 1
%r.0 = call i32 @llvm.ctpop.i32(i32 %a)
store i32 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i32 @llvm.ctlz.i32(i32 %a, i1 false)
store i32 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
%r.2 = call i32 @llvm.cttz.i32(i32 %a, i1 false)
store i32 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.3 = call i32 @llvm.abs.i32(i32 %a, i1 false)
store i32 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 12), align 1
%r.4 = call i32 @llvm.smax.i32(i32 %a, i32 %b)
store i32 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%r.5 = call i32 @llvm.smin.i32(i32 %a, i32 %b)
store i32 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 20), align 1
%r.6 = call i32 @llvm.umax.i32(i32 %a, i32 %b)
store i32 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
%r.7 = call i32 @llvm.umin.i32(i32 %a, i32 %b)
store i32 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 28), align 1
ret void
}

; ctpop ctlz cttz abs
define internal void @bits.4(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%r.0 = call i64 @llvm.ctpop.i64(i64 %a)
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i64 @llvm.ctlz.i64(i64 %a, i1 false)
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.2 = call i64 @llvm.cttz.i64(i64 %a, i1 false)
store i64 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%r.3 = call i64 @llvm.abs.i64(i64 %a, i1 false)
store i64 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
ret void
}

; ctpop ctlz
define internal void @bits.5(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%r.0 = call i128 @llvm.ctpop.i128(i128 %a)
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i128 @llvm.ctlz.i128(i128 %a, i1 false)
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; cttz abs
define internal void @bits.6(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%r.0 = call i128 @llvm.cttz.i128(i128 %a, i1 false)
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i128 @llvm.abs.i128(i128 %a, i1 false)
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; ctlz.nonzero
define internal void @bits.7(ptr addrspace(4) %in) noinline {
%a = load i8, ptr addrspace(4) %in, align 1
%r.0 = call i8 @llvm.ctlz.i8(i8 %a, i1 true)
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
ret void
}

; ctlz.nonzero
define internal void @bits.8(ptr addrspace(4) %in) noinline {
%a = load i16, ptr addrspace(4) %in, align 1
%r.0 = call i16 @llvm.ctlz.i16(i16 %a, i1 true)
store i16 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
ret void
}

; ctlz.nonzero
define internal void @bits.9(ptr addrspace(4) %in) noinline {
%a = load i32, ptr addrspace(4) %in, align 1
%r.0 = call i32 @llvm.ctlz.i32(i32 %a, i1 true)
store i32 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
ret void
}

; ctlz.nonzero
define internal void @bits.10(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%r.0 = call i64 @llvm.ctlz.i64(i64 %a, i1 true)
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
ret void
}

; ctlz.nonzero
define internal void @bits.11(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%r.0 = call i128 @llvm.ctlz.i128(i128 %a, i1 true)
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
ret void
}

; cttz.nonzero
define internal void @bits.12(ptr addrspace(4) %in) noinline {
%a = load i8, ptr addrspace(4) %in, align 1
%r.0 = call i8 @llvm.cttz.i8(i8 %a, i1 true)
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
ret void
}

; cttz.nonzero
define internal void @bits.13(ptr addrspace(4) %in) noinline {
%a = load i16, ptr addrspace(4) %in, align 1
%r.0 = call i16 @llvm.cttz.i16(i16 %a, i1 true)
store i16 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
ret void
}

; cttz.nonzero
define internal void @bits.14(ptr addrspace(4) %in) noinline {
%a = load i32, ptr addrspace(4) %in, align 1
%r.0 = call i32 @llvm.cttz.i32(i32 %a, i1 true)
store i32 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
ret void
}

; cttz.nonzero
define internal void @bits.15(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%r.0 = call i64 @llvm.cttz.i64(i64 %a, i1 true)
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
ret void
}

; cttz.nonzero
define internal void @bits.16(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%r.0 = call i128 @llvm.cttz.i128(i128 %a, i1 true)
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
ret void
}

; smax smin umax umin
define internal void @bits.17(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i64, ptr addrspace(4) %p1, align 1
%r.0 = call i64 @llvm.smax.i64(i64 %a, i64 %b)
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i64 @llvm.smin.i64(i64 %a, i64 %b)
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.2 = call i64 @llvm.umax.i64(i64 %a, i64 %b)
store i64 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%r.3 = call i64 @llvm.umin.i64(i64 %a, i64 %b)
store i64 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
ret void
}

; smax smin
define internal void @bits.18(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%r.0 = call i128 @llvm.smax.i128(i128 %a, i128 %b)
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i128 @llvm.smin.i128(i128 %a, i128 %b)
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; umax umin
define internal void @bits.19(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%r.0 = call i128 @llvm.umax.i128(i128 %a, i128 %b)
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i128 @llvm.umin.i128(i128 %a, i128 %b)
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

define void @run_tests() {
  store i16 0, ptr addrspace(4) @pos
  call void @each(ptr @bits.0, i16 7, i16 65535)
  call void @each(ptr @bits.1, i16 8, i16 65535)
  call void @each(ptr @bits.2, i16 16, i16 65535)
  call void @each(ptr @bits.3, i16 32, i16 65535)
  call void @each(ptr @bits.4, i16 32, i16 65535)
  call void @each(ptr @bits.5, i16 32, i16 65535)
  call void @each(ptr @bits.6, i16 32, i16 65535)
  call void @each(ptr @bits.7, i16 1, i16 64511)
  call void @each(ptr @bits.8, i16 2, i16 64511)
  call void @each(ptr @bits.9, i16 4, i16 65535)
  call void @each(ptr @bits.10, i16 8, i16 65535)
  call void @each(ptr @bits.11, i16 16, i16 65535)
  call void @each(ptr @bits.12, i16 1, i16 64511)
  call void @each(ptr @bits.13, i16 2, i16 64511)
  call void @each(ptr @bits.14, i16 4, i16 65535)
  call void @each(ptr @bits.15, i16 8, i16 65535)
  call void @each(ptr @bits.16, i16 16, i16 65535)
  call void @each(ptr @bits.17, i16 32, i16 65535)
  call void @each(ptr @bits.18, i16 32, i16 65535)
  call void @each(ptr @bits.19, i16 32, i16 65535)
  ret void
}
