; Written by corpus/ops.py --write. Each two bytes are the checksum of the results of one function. To find the
; operation that is wrong, run corpus/ops.py with its name.
; RUN: => 49 70 20 0f 26 ff d1 34 6b 61 de 8b fa e5 2a 5e 4f ce e9 e6 48 b2 04 93 f3 03 df 4d 89 d0 a9 d0 96 9a 2f b6 e9 1c c2 32 43 79 fc 07 60 75 69 15 dd c8 97 b0 16 e1
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
@side = internal addrspace(4) global i8 0
@in = internal addrspace(4) global [512 x i8] c"\52\1D\00\80\2E\6F\C0\EE\2B\00\00\00\00\00\00\00\01\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\CD\46\68\11\88\72\4E\46\13\9A\FF\4A\01\00\00\00\0F\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\1A\00\00\00\02\80\00\00\EB\FA\00\80\00\00\00\80\01\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\80\80\00\1A\83\0E\00\00\00\00\00\00\00\00\00\80\05\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\03\AB\DF\74\00\00\00\00\00\00\00\00\00\00\00\00\23\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\10\FF\00\80\02\00\00\00\FF\FF\FF\FF\FF\FF\FF\FF\03\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\29\61\04\51\8F\B1\FD\FF\7F\80\00\00\00\FF\FF\FF\0A\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\ED\00\7F\FF\51\FD\D1\00\6A\D6\EE\E3\7F\00\FF\FF\0D\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\2D\80\00\00\00\00\00\00\12\BA\F9\FF\80\FF\F8\FF\10\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\FF\E4\70\FE\00\FF\01\00\FF\FF\FF\FF\FF\FF\FF\FF\50\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\57\8C\FF\FF\FF\FF\FF\FF\FF\FF\39\0D\FF\FF\FF\FF\01\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\B4\D4\19\6C\09\DA\08\00\00\00\00\00\00\00\00\80\0F\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\01\00\FF\FF\00\00\00\80\57\FA\FF\FF\FF\00\00\00\10\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\32\E6\C6\9F\62\CE\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\01\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\7F\80\00\00\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\4C\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\01\10\FF\FF\00\00\00\80\FF\FF\FF\FF\FF\FF\FF\FF\01\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00"
@tmp = internal addrspace(4) global [106 x i8] zeroinitializer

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

; shl lshr ashr ushl.sat sshl.sat
define internal void @shift.0(ptr addrspace(4) %in) noinline {
%a = load i8, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i8, ptr addrspace(4) %p1, align 1
%r.0 = shl i8 %a, %b
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = shl i8 %a, 0
store i8 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%r.2 = shl i8 %a, 1
store i8 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 2), align 1
%r.3 = shl i8 %a, 2
store i8 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 3), align 1
%r.4 = shl i8 %a, 3
store i8 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
%r.5 = shl i8 %a, 4
store i8 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 5), align 1
%r.6 = shl i8 %a, 5
store i8 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 6), align 1
%r.7 = shl i8 %a, 6
store i8 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 7), align 1
%r.8 = shl i8 %a, 7
store i8 %r.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.9 = lshr i8 %a, %b
store i8 %r.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 9), align 1
%r.10 = lshr i8 %a, 0
store i8 %r.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 10), align 1
%r.11 = lshr i8 %a, 1
store i8 %r.11, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 11), align 1
%r.12 = lshr i8 %a, 2
store i8 %r.12, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 12), align 1
%r.13 = lshr i8 %a, 3
store i8 %r.13, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 13), align 1
%r.14 = lshr i8 %a, 4
store i8 %r.14, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 14), align 1
%r.15 = lshr i8 %a, 5
store i8 %r.15, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 15), align 1
%r.16 = lshr i8 %a, 6
store i8 %r.16, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%r.17 = lshr i8 %a, 7
store i8 %r.17, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 17), align 1
%r.18 = ashr i8 %a, %b
store i8 %r.18, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 18), align 1
%r.19 = ashr i8 %a, 0
store i8 %r.19, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 19), align 1
%r.20 = ashr i8 %a, 1
store i8 %r.20, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 20), align 1
%r.21 = ashr i8 %a, 2
store i8 %r.21, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 21), align 1
%r.22 = ashr i8 %a, 3
store i8 %r.22, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 22), align 1
%r.23 = ashr i8 %a, 4
store i8 %r.23, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 23), align 1
%r.24 = ashr i8 %a, 5
store i8 %r.24, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
%r.25 = ashr i8 %a, 6
store i8 %r.25, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 25), align 1
%r.26 = ashr i8 %a, 7
store i8 %r.26, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 26), align 1
%r.27 = call i8 @llvm.ushl.sat.i8(i8 %a, i8 %b)
store i8 %r.27, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 27), align 1
%r.28 = call i8 @llvm.sshl.sat.i8(i8 %a, i8 %b)
store i8 %r.28, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 28), align 1
ret void
}

; shl lshr ashr ushl.sat sshl.sat
define internal void @shift.1(ptr addrspace(4) %in) noinline {
%a = load i16, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i16, ptr addrspace(4) %p1, align 1
%r.0 = shl i16 %a, %b
store i16 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = shl i16 %a, 0
store i16 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 2), align 1
%r.2 = shl i16 %a, 1
store i16 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
%r.3 = shl i16 %a, 2
store i16 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 6), align 1
%r.4 = shl i16 %a, 3
store i16 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.5 = shl i16 %a, 4
store i16 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 10), align 1
%r.6 = shl i16 %a, 5
store i16 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 12), align 1
%r.7 = shl i16 %a, 6
store i16 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 14), align 1
%r.8 = shl i16 %a, 7
store i16 %r.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%r.9 = shl i16 %a, 8
store i16 %r.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 18), align 1
%r.10 = shl i16 %a, 9
store i16 %r.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 20), align 1
%r.11 = shl i16 %a, 10
store i16 %r.11, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 22), align 1
%r.12 = shl i16 %a, 11
store i16 %r.12, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
%r.13 = shl i16 %a, 12
store i16 %r.13, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 26), align 1
%r.14 = shl i16 %a, 13
store i16 %r.14, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 28), align 1
%r.15 = shl i16 %a, 14
store i16 %r.15, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 30), align 1
%r.16 = shl i16 %a, 15
store i16 %r.16, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 32), align 1
%r.17 = lshr i16 %a, %b
store i16 %r.17, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 34), align 1
%r.18 = lshr i16 %a, 0
store i16 %r.18, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 36), align 1
%r.19 = lshr i16 %a, 1
store i16 %r.19, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 38), align 1
%r.20 = lshr i16 %a, 2
store i16 %r.20, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 40), align 1
%r.21 = lshr i16 %a, 3
store i16 %r.21, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 42), align 1
%r.22 = lshr i16 %a, 4
store i16 %r.22, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 44), align 1
%r.23 = lshr i16 %a, 5
store i16 %r.23, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 46), align 1
%r.24 = lshr i16 %a, 6
store i16 %r.24, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 48), align 1
%r.25 = lshr i16 %a, 7
store i16 %r.25, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 50), align 1
%r.26 = lshr i16 %a, 8
store i16 %r.26, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 52), align 1
%r.27 = lshr i16 %a, 9
store i16 %r.27, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 54), align 1
%r.28 = lshr i16 %a, 10
store i16 %r.28, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 56), align 1
%r.29 = lshr i16 %a, 11
store i16 %r.29, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 58), align 1
%r.30 = lshr i16 %a, 12
store i16 %r.30, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 60), align 1
%r.31 = lshr i16 %a, 13
store i16 %r.31, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 62), align 1
%r.32 = lshr i16 %a, 14
store i16 %r.32, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 64), align 1
%r.33 = lshr i16 %a, 15
store i16 %r.33, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 66), align 1
%r.34 = ashr i16 %a, %b
store i16 %r.34, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 68), align 1
%r.35 = ashr i16 %a, 0
store i16 %r.35, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 70), align 1
%r.36 = ashr i16 %a, 1
store i16 %r.36, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 72), align 1
%r.37 = ashr i16 %a, 2
store i16 %r.37, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 74), align 1
%r.38 = ashr i16 %a, 3
store i16 %r.38, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 76), align 1
%r.39 = ashr i16 %a, 4
store i16 %r.39, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 78), align 1
%r.40 = ashr i16 %a, 5
store i16 %r.40, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 80), align 1
%r.41 = ashr i16 %a, 6
store i16 %r.41, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 82), align 1
%r.42 = ashr i16 %a, 7
store i16 %r.42, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 84), align 1
%r.43 = ashr i16 %a, 8
store i16 %r.43, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 86), align 1
%r.44 = ashr i16 %a, 9
store i16 %r.44, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 88), align 1
%r.45 = ashr i16 %a, 10
store i16 %r.45, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 90), align 1
%r.46 = ashr i16 %a, 11
store i16 %r.46, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 92), align 1
%r.47 = ashr i16 %a, 12
store i16 %r.47, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 94), align 1
%r.48 = ashr i16 %a, 13
store i16 %r.48, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 96), align 1
%r.49 = ashr i16 %a, 14
store i16 %r.49, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 98), align 1
%r.50 = ashr i16 %a, 15
store i16 %r.50, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 100), align 1
%r.51 = call i16 @llvm.ushl.sat.i16(i16 %a, i16 %b)
store i16 %r.51, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 102), align 1
%r.52 = call i16 @llvm.sshl.sat.i16(i16 %a, i16 %b)
store i16 %r.52, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 104), align 1
ret void
}

; shl lshr ashr ushl.sat sshl.sat
define internal void @shift.2(ptr addrspace(4) %in) noinline {
%a = load i32, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i32, ptr addrspace(4) %p1, align 1
%r.0 = shl i32 %a, %b
store i32 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = shl i32 %a, 1
store i32 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
%r.2 = shl i32 %a, 7
store i32 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.3 = shl i32 %a, 8
store i32 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 12), align 1
%r.4 = shl i32 %a, 16
store i32 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%r.5 = shl i32 %a, 31
store i32 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 20), align 1
%r.6 = shl i32 %a, 31
store i32 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
%r.7 = lshr i32 %a, %b
store i32 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 28), align 1
%r.8 = lshr i32 %a, 1
store i32 %r.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 32), align 1
%r.9 = lshr i32 %a, 7
store i32 %r.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 36), align 1
%r.10 = lshr i32 %a, 8
store i32 %r.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 40), align 1
%r.11 = lshr i32 %a, 16
store i32 %r.11, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 44), align 1
%r.12 = lshr i32 %a, 31
store i32 %r.12, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 48), align 1
%r.13 = lshr i32 %a, 31
store i32 %r.13, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 52), align 1
%r.14 = ashr i32 %a, %b
store i32 %r.14, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 56), align 1
%r.15 = ashr i32 %a, 1
store i32 %r.15, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 60), align 1
%r.16 = ashr i32 %a, 7
store i32 %r.16, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 64), align 1
%r.17 = ashr i32 %a, 8
store i32 %r.17, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 68), align 1
%r.18 = ashr i32 %a, 16
store i32 %r.18, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 72), align 1
%r.19 = ashr i32 %a, 31
store i32 %r.19, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 76), align 1
%r.20 = ashr i32 %a, 31
store i32 %r.20, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 80), align 1
%r.21 = call i32 @llvm.ushl.sat.i32(i32 %a, i32 %b)
store i32 %r.21, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 84), align 1
%r.22 = call i32 @llvm.sshl.sat.i32(i32 %a, i32 %b)
store i32 %r.22, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 88), align 1
ret void
}

; shl
define internal void @shift.3(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i64, ptr addrspace(4) %p1, align 1
%r.0 = shl i64 %a, %b
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = shl i64 %a, 1
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.2 = shl i64 %a, 7
store i64 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%r.3 = shl i64 %a, 8
store i64 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
ret void
}

; shl lshr
define internal void @shift.4(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i64, ptr addrspace(4) %p1, align 1
%r.0 = shl i64 %a, 16
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = shl i64 %a, 31
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.2 = shl i64 %a, 63
store i64 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%r.3 = lshr i64 %a, %b
store i64 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
ret void
}

; shl
define internal void @shift.5(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%r.0 = shl i128 %a, %b
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = shl i128 %a, 1
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; shl
define internal void @shift.6(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%r.0 = shl i128 %a, 7
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = shl i128 %a, 8
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; shl
define internal void @shift.7(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%r.0 = shl i128 %a, 16
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = shl i128 %a, 31
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; shl lshr
define internal void @shift.8(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%r.0 = shl i128 %a, 127
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = lshr i128 %a, %b
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; shl.masked lshr.masked ashr.masked
define internal void @shift.9(ptr addrspace(4) %in) noinline {
%a = load i8, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i8, ptr addrspace(4) %p1, align 1
%m.0 = and i8 %b, 7
%r.0 = shl i8 %a, %m.0
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%m.1 = and i8 %b, 7
%r.1 = lshr i8 %a, %m.1
store i8 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%m.2 = and i8 %b, 7
%r.2 = ashr i8 %a, %m.2
store i8 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 2), align 1
ret void
}

; shl.masked lshr.masked ashr.masked
define internal void @shift.10(ptr addrspace(4) %in) noinline {
%a = load i16, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i16, ptr addrspace(4) %p1, align 1
%m.0 = and i16 %b, 15
%r.0 = shl i16 %a, %m.0
store i16 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%m.1 = and i16 %b, 15
%r.1 = lshr i16 %a, %m.1
store i16 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 2), align 1
%m.2 = and i16 %b, 15
%r.2 = ashr i16 %a, %m.2
store i16 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
ret void
}

; shl.masked lshr.masked ashr.masked
define internal void @shift.11(ptr addrspace(4) %in) noinline {
%a = load i32, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i32, ptr addrspace(4) %p1, align 1
%m.0 = and i32 %b, 31
%r.0 = shl i32 %a, %m.0
store i32 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%m.1 = and i32 %b, 31
%r.1 = lshr i32 %a, %m.1
store i32 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
%m.2 = and i32 %b, 31
%r.2 = ashr i32 %a, %m.2
store i32 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
ret void
}

; shl.masked lshr.masked ashr.masked
define internal void @shift.12(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i64, ptr addrspace(4) %p1, align 1
%m.0 = and i64 %b, 63
%r.0 = shl i64 %a, %m.0
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%m.1 = and i64 %b, 63
%r.1 = lshr i64 %a, %m.1
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%m.2 = and i64 %b, 63
%r.2 = ashr i64 %a, %m.2
store i64 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; shl.masked lshr.masked
define internal void @shift.13(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%m.0 = and i128 %b, 127
%r.0 = shl i128 %a, %m.0
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%m.1 = and i128 %b, 127
%r.1 = lshr i128 %a, %m.1
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; lshr
define internal void @shift.14(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i64, ptr addrspace(4) %p1, align 1
%r.0 = lshr i64 %a, 1
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = lshr i64 %a, 7
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.2 = lshr i64 %a, 8
store i64 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%r.3 = lshr i64 %a, 16
store i64 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
ret void
}

; lshr ashr
define internal void @shift.15(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i64, ptr addrspace(4) %p1, align 1
%r.0 = lshr i64 %a, 31
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = lshr i64 %a, 63
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.2 = ashr i64 %a, %b
store i64 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%r.3 = ashr i64 %a, 1
store i64 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
ret void
}

; lshr
define internal void @shift.16(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%r.0 = lshr i128 %a, 1
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = lshr i128 %a, 7
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; lshr
define internal void @shift.17(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%r.0 = lshr i128 %a, 8
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = lshr i128 %a, 16
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; lshr
define internal void @shift.18(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%r.0 = lshr i128 %a, 31
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = lshr i128 %a, 127
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; ashr
define internal void @shift.19(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i64, ptr addrspace(4) %p1, align 1
%r.0 = ashr i64 %a, 7
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = ashr i64 %a, 8
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.2 = ashr i64 %a, 16
store i64 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%r.3 = ashr i64 %a, 31
store i64 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
ret void
}

; ashr ushl.sat sshl.sat
define internal void @shift.20(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i64, ptr addrspace(4) %p1, align 1
%r.0 = ashr i64 %a, 63
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i64 @llvm.ushl.sat.i64(i64 %a, i64 %b)
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.2 = call i64 @llvm.sshl.sat.i64(i64 %a, i64 %b)
store i64 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; ashr
define internal void @shift.21(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%r.0 = ashr i128 %a, %b
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = ashr i128 %a, 1
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; ashr
define internal void @shift.22(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%r.0 = ashr i128 %a, 7
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = ashr i128 %a, 8
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; ashr
define internal void @shift.23(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%r.0 = ashr i128 %a, 16
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = ashr i128 %a, 31
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; ashr ushl.sat
define internal void @shift.24(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%r.0 = ashr i128 %a, 127
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i128 @llvm.ushl.sat.i128(i128 %a, i128 %b)
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; ashr.masked
define internal void @shift.25(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%m.0 = and i128 %b, 127
%r.0 = ashr i128 %a, %m.0
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
ret void
}

; sshl.sat
define internal void @shift.26(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%r.0 = call i128 @llvm.sshl.sat.i128(i128 %a, i128 %b)
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
ret void
}

define void @run_tests() {
  store i16 0, ptr addrspace(4) @pos
  call void @each(ptr @shift.0, i16 29, i16 42029)
  call void @each(ptr @shift.1, i16 106, i16 44271)
  call void @each(ptr @shift.2, i16 92, i16 48623)
  call void @each(ptr @shift.3, i16 32, i16 48639)
  call void @each(ptr @shift.4, i16 32, i16 48639)
  call void @each(ptr @shift.5, i16 32, i16 65535)
  call void @each(ptr @shift.6, i16 32, i16 65535)
  call void @each(ptr @shift.7, i16 32, i16 65535)
  call void @each(ptr @shift.8, i16 32, i16 65535)
  call void @each(ptr @shift.9, i16 3, i16 65535)
  call void @each(ptr @shift.10, i16 6, i16 65535)
  call void @each(ptr @shift.11, i16 12, i16 65535)
  call void @each(ptr @shift.12, i16 24, i16 65535)
  call void @each(ptr @shift.13, i16 32, i16 65535)
  call void @each(ptr @shift.14, i16 32, i16 65535)
  call void @each(ptr @shift.15, i16 32, i16 48639)
  call void @each(ptr @shift.16, i16 32, i16 65535)
  call void @each(ptr @shift.17, i16 32, i16 65535)
  call void @each(ptr @shift.18, i16 32, i16 65535)
  call void @each(ptr @shift.19, i16 32, i16 65535)
  call void @each(ptr @shift.20, i16 24, i16 48639)
  call void @each(ptr @shift.21, i16 32, i16 65535)
  call void @each(ptr @shift.22, i16 32, i16 65535)
  call void @each(ptr @shift.23, i16 32, i16 65535)
  call void @each(ptr @shift.24, i16 32, i16 65535)
  call void @each(ptr @shift.25, i16 16, i16 65535)
  call void @each(ptr @shift.26, i16 16, i16 65535)
  ret void
}
