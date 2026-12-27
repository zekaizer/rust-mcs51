; Written by corpus/ops.py --write. Each two bytes are the checksum of the results of one function. To find the
; operation that is wrong, run corpus/ops.py with its name.
; RUN: => 5d 13 db 7c 7d 9c cb 7f ed 54 3c 18 fe db 17 00 f5 0c 2c 00 cc 01 79 30 c8 03 b0 43 be 07 cc 86 ab 86 ac 8f d6 c8 14 86 91 58 f1 de e7 d4 7e 23
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
@side = internal addrspace(4) global i8 0
@in = internal addrspace(4) global [256 x i8] c"\EF\81\6F\00\00\00\00\00\00\00\00\00\00\00\00\80\8D\8E\FF\FF\00\00\00\00\00\00\00\00\00\00\00\00\02\00\F3\A8\5F\00\80\10\00\00\00\00\00\00\00\80\E1\FF\FF\FF\00\00\00\00\00\00\00\00\00\00\00\80\69\6B\44\FF\10\54\FF\FF\00\00\00\00\00\00\00\00\D7\EC\FE\05\00\FF\FF\FF\FF\80\FF\FF\00\00\00\00\DA\3C\00\00\00\00\00\00\E3\CD\0E\FB\FF\FF\FF\FF\61\16\EA\80\01\C9\22\B0\1E\E7\B1\7D\67\8C\FF\FF\00\00\00\80\00\00\00\00\FF\68\53\FF\FF\FF\FF\FF\D7\C5\88\E0\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\96\FE\7F\9A\0B\44\00\00\FF\FF\FF\FF\FF\FF\FF\FF\FE\FF\FF\FF\FF\FF\FF\FF\00\00\00\00\00\00\00\00\82\FF\00\00\00\00\00\00\D7\77\00\00\ED\F0\FF\FF\00\00\00\80\00\00\00\80\FF\FF\FF\FF\FF\FF\FF\FF\00\80\7F\02\00\00\00\00\00\00\00\00\00\00\00\00\C6\F3\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF"
@tmp = internal addrspace(4) global [116 x i8] zeroinitializer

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

; zext8 sext8 zext16 sext16 zext32 sext32 zext64 sext64 zext128 sext128
define internal void @convert.0(ptr addrspace(4) %in) noinline {
%a = load i1, ptr addrspace(4) %in, align 1
%r.0 = zext i1 %a to i8
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = sext i1 %a to i8
store i8 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%r.2 = zext i1 %a to i16
store i16 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 2), align 1
%r.3 = sext i1 %a to i16
store i16 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
%r.4 = zext i1 %a to i32
store i32 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 6), align 1
%r.5 = sext i1 %a to i32
store i32 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 10), align 1
%r.6 = zext i1 %a to i64
store i64 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 14), align 1
%r.7 = sext i1 %a to i64
store i64 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 22), align 1
%r.8 = zext i1 %a to i128
store i128 %r.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 30), align 1
%r.9 = sext i1 %a to i128
store i128 %r.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 46), align 1
ret void
}

; zext16 sext16 zext32 sext32 zext64 sext64 zext128 sext128 trunc1 zext.in1 sext.in1 zext.in3 sext.in3 zext.in4 sext.in4 zext.in7 sext.in7
define internal void @convert.1(ptr addrspace(4) %in) noinline {
%a = load i8, ptr addrspace(4) %in, align 1
%r.0 = zext i8 %a to i16
store i16 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = sext i8 %a to i16
store i16 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 2), align 1
%r.2 = zext i8 %a to i32
store i32 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
%r.3 = sext i8 %a to i32
store i32 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.4 = zext i8 %a to i64
store i64 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 12), align 1
%r.5 = sext i8 %a to i64
store i64 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 20), align 1
%r.6 = zext i8 %a to i128
store i128 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 28), align 1
%r.7 = sext i8 %a to i128
store i128 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 44), align 1
%t.8 = trunc i8 %a to i1
%r.8 = zext i1 %t.8 to i8
store i8 %r.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 60), align 1
%t.9 = trunc i8 %a to i1
%r.9 = zext i1 %t.9 to i8
store i8 %r.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 61), align 1
%t.10 = trunc i8 %a to i1
%r.10 = sext i1 %t.10 to i8
store i8 %r.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 62), align 1
%t.11 = trunc i8 %a to i3
%r.11 = zext i3 %t.11 to i8
store i8 %r.11, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 63), align 1
%t.12 = trunc i8 %a to i3
%r.12 = sext i3 %t.12 to i8
store i8 %r.12, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 64), align 1
%t.13 = trunc i8 %a to i4
%r.13 = zext i4 %t.13 to i8
store i8 %r.13, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 65), align 1
%t.14 = trunc i8 %a to i4
%r.14 = sext i4 %t.14 to i8
store i8 %r.14, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 66), align 1
%t.15 = trunc i8 %a to i7
%r.15 = zext i7 %t.15 to i8
store i8 %r.15, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 67), align 1
%t.16 = trunc i8 %a to i7
%r.16 = sext i7 %t.16 to i8
store i8 %r.16, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 68), align 1
ret void
}

; zext32 sext32 zext64 sext64 zext128 sext128 trunc1 trunc8 zext.in1 sext.in1 zext.in3 sext.in3 zext.in4 sext.in4 zext.in7 sext.in7 zext.in8 sext.in8 zext.in12 sext.in12
define internal void @convert.2(ptr addrspace(4) %in) noinline {
%a = load i16, ptr addrspace(4) %in, align 1
%r.0 = zext i16 %a to i32
store i32 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = sext i16 %a to i32
store i32 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
%r.2 = zext i16 %a to i64
store i64 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.3 = sext i16 %a to i64
store i64 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%r.4 = zext i16 %a to i128
store i128 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
%r.5 = sext i16 %a to i128
store i128 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 40), align 1
%t.6 = trunc i16 %a to i1
%r.6 = zext i1 %t.6 to i8
store i8 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 56), align 1
%t.7 = trunc i16 %a to i8
%r.7 = freeze i8 %t.7
store i8 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 57), align 1
%t.8 = trunc i16 %a to i1
%r.8 = zext i1 %t.8 to i16
store i16 %r.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 58), align 1
%t.9 = trunc i16 %a to i1
%r.9 = sext i1 %t.9 to i16
store i16 %r.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 60), align 1
%t.10 = trunc i16 %a to i3
%r.10 = zext i3 %t.10 to i16
store i16 %r.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 62), align 1
%t.11 = trunc i16 %a to i3
%r.11 = sext i3 %t.11 to i16
store i16 %r.11, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 64), align 1
%t.12 = trunc i16 %a to i4
%r.12 = zext i4 %t.12 to i16
store i16 %r.12, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 66), align 1
%t.13 = trunc i16 %a to i4
%r.13 = sext i4 %t.13 to i16
store i16 %r.13, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 68), align 1
%t.14 = trunc i16 %a to i7
%r.14 = zext i7 %t.14 to i16
store i16 %r.14, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 70), align 1
%t.15 = trunc i16 %a to i7
%r.15 = sext i7 %t.15 to i16
store i16 %r.15, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 72), align 1
%t.16 = trunc i16 %a to i8
%r.16 = zext i8 %t.16 to i16
store i16 %r.16, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 74), align 1
%t.17 = trunc i16 %a to i8
%r.17 = sext i8 %t.17 to i16
store i16 %r.17, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 76), align 1
%t.18 = trunc i16 %a to i12
%r.18 = zext i12 %t.18 to i16
store i16 %r.18, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 78), align 1
%t.19 = trunc i16 %a to i12
%r.19 = sext i12 %t.19 to i16
store i16 %r.19, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 80), align 1
ret void
}

; zext64 sext64 zext128 sext128 trunc1 trunc8 trunc16 zext.in1 sext.in1 zext.in3 sext.in3 zext.in4 sext.in4 zext.in7 sext.in7 zext.in8 sext.in8 zext.in12 sext.in12 zext.in16 sext.in16 zext.in24 sext.in24
define internal void @convert.3(ptr addrspace(4) %in) noinline {
%a = load i32, ptr addrspace(4) %in, align 1
%r.0 = zext i32 %a to i64
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = sext i32 %a to i64
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.2 = zext i32 %a to i128
store i128 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%r.3 = sext i32 %a to i128
store i128 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 32), align 1
%t.4 = trunc i32 %a to i1
%r.4 = zext i1 %t.4 to i8
store i8 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 48), align 1
%t.5 = trunc i32 %a to i8
%r.5 = freeze i8 %t.5
store i8 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 49), align 1
%t.6 = trunc i32 %a to i16
%r.6 = freeze i16 %t.6
store i16 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 50), align 1
%t.7 = trunc i32 %a to i1
%r.7 = zext i1 %t.7 to i32
store i32 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 52), align 1
%t.8 = trunc i32 %a to i1
%r.8 = sext i1 %t.8 to i32
store i32 %r.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 56), align 1
%t.9 = trunc i32 %a to i3
%r.9 = zext i3 %t.9 to i32
store i32 %r.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 60), align 1
%t.10 = trunc i32 %a to i3
%r.10 = sext i3 %t.10 to i32
store i32 %r.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 64), align 1
%t.11 = trunc i32 %a to i4
%r.11 = zext i4 %t.11 to i32
store i32 %r.11, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 68), align 1
%t.12 = trunc i32 %a to i4
%r.12 = sext i4 %t.12 to i32
store i32 %r.12, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 72), align 1
%t.13 = trunc i32 %a to i7
%r.13 = zext i7 %t.13 to i32
store i32 %r.13, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 76), align 1
%t.14 = trunc i32 %a to i7
%r.14 = sext i7 %t.14 to i32
store i32 %r.14, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 80), align 1
%t.15 = trunc i32 %a to i8
%r.15 = zext i8 %t.15 to i32
store i32 %r.15, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 84), align 1
%t.16 = trunc i32 %a to i8
%r.16 = sext i8 %t.16 to i32
store i32 %r.16, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 88), align 1
%t.17 = trunc i32 %a to i12
%r.17 = zext i12 %t.17 to i32
store i32 %r.17, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 92), align 1
%t.18 = trunc i32 %a to i12
%r.18 = sext i12 %t.18 to i32
store i32 %r.18, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 96), align 1
%t.19 = trunc i32 %a to i16
%r.19 = zext i16 %t.19 to i32
store i32 %r.19, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 100), align 1
%t.20 = trunc i32 %a to i16
%r.20 = sext i16 %t.20 to i32
store i32 %r.20, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 104), align 1
%t.21 = trunc i32 %a to i24
%r.21 = zext i24 %t.21 to i32
store i32 %r.21, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 108), align 1
%t.22 = trunc i32 %a to i24
%r.22 = sext i24 %t.22 to i32
store i32 %r.22, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 112), align 1
ret void
}

; zext128 sext128
define internal void @convert.4(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%r.0 = zext i64 %a to i128
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = sext i64 %a to i128
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; trunc1 trunc8 trunc16 trunc32 zext.in1 sext.in1 zext.in3
define internal void @convert.5(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%t.0 = trunc i64 %a to i1
%r.0 = zext i1 %t.0 to i8
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%t.1 = trunc i64 %a to i8
%r.1 = freeze i8 %t.1
store i8 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%t.2 = trunc i64 %a to i16
%r.2 = freeze i16 %t.2
store i16 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 2), align 1
%t.3 = trunc i64 %a to i32
%r.3 = freeze i32 %t.3
store i32 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
%t.4 = trunc i64 %a to i1
%r.4 = zext i1 %t.4 to i64
store i64 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%t.5 = trunc i64 %a to i1
%r.5 = sext i1 %t.5 to i64
store i64 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%t.6 = trunc i64 %a to i3
%r.6 = zext i3 %t.6 to i64
store i64 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
ret void
}

; trunc1 trunc8 trunc16 trunc32 trunc64 zext.in1
define internal void @convert.6(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%t.0 = trunc i128 %a to i1
%r.0 = zext i1 %t.0 to i8
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%t.1 = trunc i128 %a to i8
%r.1 = freeze i8 %t.1
store i8 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%t.2 = trunc i128 %a to i16
%r.2 = freeze i16 %t.2
store i16 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 2), align 1
%t.3 = trunc i128 %a to i32
%r.3 = freeze i32 %t.3
store i32 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
%t.4 = trunc i128 %a to i64
%r.4 = freeze i64 %t.4
store i64 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%t.5 = trunc i128 %a to i1
%r.5 = zext i1 %t.5 to i128
store i128 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; sext.in1 zext.in3
define internal void @convert.7(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%t.0 = trunc i128 %a to i1
%r.0 = sext i1 %t.0 to i128
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%t.1 = trunc i128 %a to i3
%r.1 = zext i3 %t.1 to i128
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; sext.in3 zext.in4 sext.in4 zext.in7
define internal void @convert.8(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%t.0 = trunc i64 %a to i3
%r.0 = sext i3 %t.0 to i64
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%t.1 = trunc i64 %a to i4
%r.1 = zext i4 %t.1 to i64
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%t.2 = trunc i64 %a to i4
%r.2 = sext i4 %t.2 to i64
store i64 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%t.3 = trunc i64 %a to i7
%r.3 = zext i7 %t.3 to i64
store i64 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
ret void
}

; sext.in3 zext.in4
define internal void @convert.9(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%t.0 = trunc i128 %a to i3
%r.0 = sext i3 %t.0 to i128
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%t.1 = trunc i128 %a to i4
%r.1 = zext i4 %t.1 to i128
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; sext.in4 zext.in7
define internal void @convert.10(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%t.0 = trunc i128 %a to i4
%r.0 = sext i4 %t.0 to i128
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%t.1 = trunc i128 %a to i7
%r.1 = zext i7 %t.1 to i128
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; sext.in7 zext.in8 sext.in8 zext.in12
define internal void @convert.11(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%t.0 = trunc i64 %a to i7
%r.0 = sext i7 %t.0 to i64
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%t.1 = trunc i64 %a to i8
%r.1 = zext i8 %t.1 to i64
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%t.2 = trunc i64 %a to i8
%r.2 = sext i8 %t.2 to i64
store i64 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%t.3 = trunc i64 %a to i12
%r.3 = zext i12 %t.3 to i64
store i64 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
ret void
}

; sext.in7 zext.in8
define internal void @convert.12(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%t.0 = trunc i128 %a to i7
%r.0 = sext i7 %t.0 to i128
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%t.1 = trunc i128 %a to i8
%r.1 = zext i8 %t.1 to i128
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; sext.in8 zext.in12
define internal void @convert.13(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%t.0 = trunc i128 %a to i8
%r.0 = sext i8 %t.0 to i128
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%t.1 = trunc i128 %a to i12
%r.1 = zext i12 %t.1 to i128
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; sext.in12 zext.in16 sext.in16 zext.in24
define internal void @convert.14(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%t.0 = trunc i64 %a to i12
%r.0 = sext i12 %t.0 to i64
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%t.1 = trunc i64 %a to i16
%r.1 = zext i16 %t.1 to i64
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%t.2 = trunc i64 %a to i16
%r.2 = sext i16 %t.2 to i64
store i64 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%t.3 = trunc i64 %a to i24
%r.3 = zext i24 %t.3 to i64
store i64 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
ret void
}

; sext.in12 zext.in16
define internal void @convert.15(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%t.0 = trunc i128 %a to i12
%r.0 = sext i12 %t.0 to i128
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%t.1 = trunc i128 %a to i16
%r.1 = zext i16 %t.1 to i128
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; sext.in16 zext.in24
define internal void @convert.16(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%t.0 = trunc i128 %a to i16
%r.0 = sext i16 %t.0 to i128
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%t.1 = trunc i128 %a to i24
%r.1 = zext i24 %t.1 to i128
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; sext.in24 zext.in32 sext.in32 zext.in33
define internal void @convert.17(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%t.0 = trunc i64 %a to i24
%r.0 = sext i24 %t.0 to i64
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%t.1 = trunc i64 %a to i32
%r.1 = zext i32 %t.1 to i64
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%t.2 = trunc i64 %a to i32
%r.2 = sext i32 %t.2 to i64
store i64 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%t.3 = trunc i64 %a to i33
%r.3 = zext i33 %t.3 to i64
store i64 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
ret void
}

; sext.in24 zext.in32
define internal void @convert.18(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%t.0 = trunc i128 %a to i24
%r.0 = sext i24 %t.0 to i128
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%t.1 = trunc i128 %a to i32
%r.1 = zext i32 %t.1 to i128
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; sext.in32 zext.in33
define internal void @convert.19(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%t.0 = trunc i128 %a to i32
%r.0 = sext i32 %t.0 to i128
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%t.1 = trunc i128 %a to i33
%r.1 = zext i33 %t.1 to i128
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; sext.in33 zext.in48 sext.in48
define internal void @convert.20(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%t.0 = trunc i64 %a to i33
%r.0 = sext i33 %t.0 to i64
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%t.1 = trunc i64 %a to i48
%r.1 = zext i48 %t.1 to i64
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%t.2 = trunc i64 %a to i48
%r.2 = sext i48 %t.2 to i64
store i64 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; sext.in33 zext.in48
define internal void @convert.21(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%t.0 = trunc i128 %a to i33
%r.0 = sext i33 %t.0 to i128
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%t.1 = trunc i128 %a to i48
%r.1 = zext i48 %t.1 to i128
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; sext.in48 zext.in64
define internal void @convert.22(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%t.0 = trunc i128 %a to i48
%r.0 = sext i48 %t.0 to i128
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%t.1 = trunc i128 %a to i64
%r.1 = zext i64 %t.1 to i128
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; sext.in64
define internal void @convert.23(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%t.0 = trunc i128 %a to i64
%r.0 = sext i64 %t.0 to i128
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
ret void
}

define void @run_tests() {
  store i16 0, ptr addrspace(4) @pos
  call void @each(ptr @convert.0, i16 62, i16 65535)
  call void @each(ptr @convert.1, i16 69, i16 65535)
  call void @each(ptr @convert.2, i16 82, i16 65535)
  call void @each(ptr @convert.3, i16 116, i16 65535)
  call void @each(ptr @convert.4, i16 32, i16 65535)
  call void @each(ptr @convert.5, i16 32, i16 65535)
  call void @each(ptr @convert.6, i16 32, i16 65535)
  call void @each(ptr @convert.7, i16 32, i16 65535)
  call void @each(ptr @convert.8, i16 32, i16 65535)
  call void @each(ptr @convert.9, i16 32, i16 65535)
  call void @each(ptr @convert.10, i16 32, i16 65535)
  call void @each(ptr @convert.11, i16 32, i16 65535)
  call void @each(ptr @convert.12, i16 32, i16 65535)
  call void @each(ptr @convert.13, i16 32, i16 65535)
  call void @each(ptr @convert.14, i16 32, i16 65535)
  call void @each(ptr @convert.15, i16 32, i16 65535)
  call void @each(ptr @convert.16, i16 32, i16 65535)
  call void @each(ptr @convert.17, i16 32, i16 65535)
  call void @each(ptr @convert.18, i16 32, i16 65535)
  call void @each(ptr @convert.19, i16 32, i16 65535)
  call void @each(ptr @convert.20, i16 24, i16 65535)
  call void @each(ptr @convert.21, i16 32, i16 65535)
  call void @each(ptr @convert.22, i16 32, i16 65535)
  call void @each(ptr @convert.23, i16 16, i16 65535)
  ret void
}
