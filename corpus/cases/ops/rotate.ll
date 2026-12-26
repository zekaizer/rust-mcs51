; Written by corpus/ops.py --write. Each two bytes are the checksum of the results of one function. To find the
; operation that is wrong, run corpus/ops.py with its name.
; RUN: => b5 63 38 d0 79 a8 5a ad cf 6c 5a f9 13 5e ca e5 a1 ef 84 64 a7 80 e4 4e
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
@side = internal addrspace(4) global i8 0
@in = internal addrspace(4) global [768 x i8] c"\00\80\FF\FF\FF\FF\FF\FF\00\00\00\00\00\00\00\80\01\80\FF\FF\FF\FF\FF\FF\00\00\00\00\00\00\00\80\CA\15\AF\7E\88\F8\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\E7\F8\C7\D0\8F\FF\FF\FF\00\00\00\00\00\00\00\80\09\A1\7D\61\09\58\7D\6A\67\F8\99\F8\E7\67\FE\FF\2E\CA\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\93\6E\F8\FF\00\00\00\80\FF\FF\FF\FF\FF\FF\FF\FF\F6\B8\BF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\79\FF\00\3B\F1\9A\FD\FF\50\00\00\00\59\00\00\00\02\FF\01\00\00\00\00\80\7F\FF\00\80\FF\FF\FF\FF\02\00\02\00\00\00\00\80\7F\FF\00\80\FF\FF\FF\FF\15\FF\7F\00\00\00\00\80\00\00\00\00\00\00\00\80\D0\0C\87\AD\3D\5F\F2\75\55\C2\00\00\00\00\00\00\85\9B\C8\FE\00\00\00\00\00\00\00\00\00\00\00\00\80\00\FF\FF\E7\FF\00\80\00\00\00\00\00\00\00\80\68\E0\01\00\FF\FF\FF\FF\00\00\00\00\00\00\00\00\77\43\35\4E\03\3A\35\51\7A\9A\63\A8\27\26\FF\FF\96\06\0E\DF\0A\78\90\34\23\B0\39\35\6C\C0\F0\FF\43\4E\01\00\00\00\00\00\00\00\00\00\00\00\00\00\D5\6C\A0\7D\2D\C8\FE\01\FF\FF\FF\FF\FF\FF\FF\FF\D5\6C\A0\7D\2D\C8\FE\01\FF\FF\FF\FF\FF\FF\FF\FF\02\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\01\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\AA\C0\89\FE\FF\FF\FF\FF\00\00\00\00\00\00\00\80\E5\64\01\00\00\00\00\00\00\00\00\00\00\00\00\00\38\FF\7F\FF\FF\FF\FF\FF\00\00\00\00\00\00\00\00\AF\C9\9F\0E\00\00\00\00\00\00\00\00\00\00\00\80\9D\4A\E0\E0\D8\9E\B6\FF\FF\FF\FF\FF\FF\FF\FF\FF\9D\4A\E0\E0\D8\9E\B6\FF\FF\FF\FF\FF\FF\FF\FF\FF\24\C4\2D\C6\FD\85\D1\3E\00\00\00\00\00\00\00\00\75\4D\0C\02\00\00\00\00\00\00\00\00\00\00\00\00\3A\FF\FF\FF\FF\FF\FF\FF\00\00\00\00\00\00\00\80\F2\00\FF\FF\00\00\00\00\FF\FF\FF\FF\FF\FF\FF\FF\81\56\01\00\00\00\00\00\19\41\E7\F4\FF\FF\FF\FF\81\56\01\00\00\00\00\00\19\41\E7\F4\FF\FF\FF\FF\C7\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\D4\E3\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\B0\1D\F2\FA\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\B0\1E\F2\FA\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\B5\B4\FD\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\3F\22\BC\00\00\00\00\80\00\00\00\00\00\00\00\80\3F\23\BC\00\00\00\00\80\00\00\00\00\00\00\00\80\0B\7F\FF\FF\00\00\00\80\D0\FF\FF\FF\01\80\00\80\BA\02\00\00\02\00\00\00\CE\C8\43\5A\FE\FF\FF\FF\5E\75\9D\9D\0A\D9\58\95\6D\EC\8F\FF\FF\FF\FF\FF\DB\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\FA\FF\FF\FF\FF\FF\FF\FF\00\00\00\00\00\00\00\80\EF\FF\FF\FF\FF\FF\FF\FF\00\00\00\00\00\00\00\80"
@tmp = internal addrspace(4) global [48 x i8] zeroinitializer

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

; fshl fshr rotl rotr bitreverse
define internal void @rotate.0(ptr addrspace(4) %in) noinline {
%a = load i8, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i8, ptr addrspace(4) %p1, align 1
%p2 = getelementptr i8, ptr addrspace(4) %in, i16 32
%c = load i8, ptr addrspace(4) %p2, align 1
%r.0 = call i8 @llvm.fshl.i8(i8 %a, i8 %b, i8 %c)
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i8 @llvm.fshr.i8(i8 %a, i8 %b, i8 %c)
store i8 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%r.2 = call i8 @llvm.fshl.i8(i8 %a, i8 %a, i8 %b)
store i8 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 2), align 1
%r.3 = call i8 @llvm.fshl.i8(i8 %a, i8 %a, i8 0)
store i8 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 3), align 1
%r.4 = call i8 @llvm.fshl.i8(i8 %a, i8 %a, i8 1)
store i8 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
%r.5 = call i8 @llvm.fshl.i8(i8 %a, i8 %a, i8 2)
store i8 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 5), align 1
%r.6 = call i8 @llvm.fshl.i8(i8 %a, i8 %a, i8 3)
store i8 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 6), align 1
%r.7 = call i8 @llvm.fshl.i8(i8 %a, i8 %a, i8 4)
store i8 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 7), align 1
%r.8 = call i8 @llvm.fshl.i8(i8 %a, i8 %a, i8 5)
store i8 %r.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.9 = call i8 @llvm.fshl.i8(i8 %a, i8 %a, i8 6)
store i8 %r.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 9), align 1
%r.10 = call i8 @llvm.fshl.i8(i8 %a, i8 %a, i8 7)
store i8 %r.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 10), align 1
%r.11 = call i8 @llvm.fshr.i8(i8 %a, i8 %a, i8 %b)
store i8 %r.11, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 11), align 1
%r.12 = call i8 @llvm.bitreverse.i8(i8 %a)
store i8 %r.12, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 12), align 1
ret void
}

; fshl fshr rotl rotr bswap bitreverse
define internal void @rotate.1(ptr addrspace(4) %in) noinline {
%a = load i16, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i16, ptr addrspace(4) %p1, align 1
%p2 = getelementptr i8, ptr addrspace(4) %in, i16 32
%c = load i16, ptr addrspace(4) %p2, align 1
%r.0 = call i16 @llvm.fshl.i16(i16 %a, i16 %b, i16 %c)
store i16 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i16 @llvm.fshr.i16(i16 %a, i16 %b, i16 %c)
store i16 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 2), align 1
%r.2 = call i16 @llvm.fshl.i16(i16 %a, i16 %a, i16 %b)
store i16 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
%r.3 = call i16 @llvm.fshl.i16(i16 %a, i16 %a, i16 0)
store i16 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 6), align 1
%r.4 = call i16 @llvm.fshl.i16(i16 %a, i16 %a, i16 1)
store i16 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.5 = call i16 @llvm.fshl.i16(i16 %a, i16 %a, i16 2)
store i16 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 10), align 1
%r.6 = call i16 @llvm.fshl.i16(i16 %a, i16 %a, i16 3)
store i16 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 12), align 1
%r.7 = call i16 @llvm.fshl.i16(i16 %a, i16 %a, i16 4)
store i16 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 14), align 1
%r.8 = call i16 @llvm.fshl.i16(i16 %a, i16 %a, i16 5)
store i16 %r.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%r.9 = call i16 @llvm.fshl.i16(i16 %a, i16 %a, i16 6)
store i16 %r.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 18), align 1
%r.10 = call i16 @llvm.fshl.i16(i16 %a, i16 %a, i16 7)
store i16 %r.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 20), align 1
%r.11 = call i16 @llvm.fshl.i16(i16 %a, i16 %a, i16 8)
store i16 %r.11, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 22), align 1
%r.12 = call i16 @llvm.fshl.i16(i16 %a, i16 %a, i16 9)
store i16 %r.12, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
%r.13 = call i16 @llvm.fshl.i16(i16 %a, i16 %a, i16 10)
store i16 %r.13, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 26), align 1
%r.14 = call i16 @llvm.fshl.i16(i16 %a, i16 %a, i16 11)
store i16 %r.14, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 28), align 1
%r.15 = call i16 @llvm.fshl.i16(i16 %a, i16 %a, i16 12)
store i16 %r.15, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 30), align 1
%r.16 = call i16 @llvm.fshl.i16(i16 %a, i16 %a, i16 13)
store i16 %r.16, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 32), align 1
%r.17 = call i16 @llvm.fshl.i16(i16 %a, i16 %a, i16 14)
store i16 %r.17, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 34), align 1
%r.18 = call i16 @llvm.fshl.i16(i16 %a, i16 %a, i16 15)
store i16 %r.18, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 36), align 1
%r.19 = call i16 @llvm.fshr.i16(i16 %a, i16 %a, i16 %b)
store i16 %r.19, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 38), align 1
%r.20 = call i16 @llvm.bswap.i16(i16 %a)
store i16 %r.20, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 40), align 1
%r.21 = call i16 @llvm.bitreverse.i16(i16 %a)
store i16 %r.21, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 42), align 1
ret void
}

; fshl fshr rotl rotr bswap bitreverse
define internal void @rotate.2(ptr addrspace(4) %in) noinline {
%a = load i32, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i32, ptr addrspace(4) %p1, align 1
%p2 = getelementptr i8, ptr addrspace(4) %in, i16 32
%c = load i32, ptr addrspace(4) %p2, align 1
%r.0 = call i32 @llvm.fshl.i32(i32 %a, i32 %b, i32 %c)
store i32 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i32 @llvm.fshr.i32(i32 %a, i32 %b, i32 %c)
store i32 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
%r.2 = call i32 @llvm.fshl.i32(i32 %a, i32 %a, i32 %b)
store i32 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.3 = call i32 @llvm.fshl.i32(i32 %a, i32 %a, i32 1)
store i32 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 12), align 1
%r.4 = call i32 @llvm.fshl.i32(i32 %a, i32 %a, i32 7)
store i32 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%r.5 = call i32 @llvm.fshl.i32(i32 %a, i32 %a, i32 8)
store i32 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 20), align 1
%r.6 = call i32 @llvm.fshl.i32(i32 %a, i32 %a, i32 16)
store i32 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
%r.7 = call i32 @llvm.fshl.i32(i32 %a, i32 %a, i32 31)
store i32 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 28), align 1
%r.8 = call i32 @llvm.fshl.i32(i32 %a, i32 %a, i32 31)
store i32 %r.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 32), align 1
%r.9 = call i32 @llvm.fshr.i32(i32 %a, i32 %a, i32 %b)
store i32 %r.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 36), align 1
%r.10 = call i32 @llvm.bswap.i32(i32 %a)
store i32 %r.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 40), align 1
%r.11 = call i32 @llvm.bitreverse.i32(i32 %a)
store i32 %r.11, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 44), align 1
ret void
}

; fshl fshr rotl
define internal void @rotate.3(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i64, ptr addrspace(4) %p1, align 1
%p2 = getelementptr i8, ptr addrspace(4) %in, i16 32
%c = load i64, ptr addrspace(4) %p2, align 1
%r.0 = call i64 @llvm.fshl.i64(i64 %a, i64 %b, i64 %c)
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i64 @llvm.fshr.i64(i64 %a, i64 %b, i64 %c)
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.2 = call i64 @llvm.fshl.i64(i64 %a, i64 %a, i64 %b)
store i64 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%r.3 = call i64 @llvm.fshl.i64(i64 %a, i64 %a, i64 1)
store i64 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
ret void
}

; fshl fshr
define internal void @rotate.4(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%p2 = getelementptr i8, ptr addrspace(4) %in, i16 32
%c = load i128, ptr addrspace(4) %p2, align 1
%r.0 = call i128 @llvm.fshl.i128(i128 %a, i128 %b, i128 %c)
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i128 @llvm.fshr.i128(i128 %a, i128 %b, i128 %c)
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; rotl
define internal void @rotate.5(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i64, ptr addrspace(4) %p1, align 1
%r.0 = call i64 @llvm.fshl.i64(i64 %a, i64 %a, i64 7)
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i64 @llvm.fshl.i64(i64 %a, i64 %a, i64 8)
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.2 = call i64 @llvm.fshl.i64(i64 %a, i64 %a, i64 16)
store i64 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%r.3 = call i64 @llvm.fshl.i64(i64 %a, i64 %a, i64 31)
store i64 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
ret void
}

; rotl rotr bswap bitreverse
define internal void @rotate.6(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i64, ptr addrspace(4) %p1, align 1
%r.0 = call i64 @llvm.fshl.i64(i64 %a, i64 %a, i64 63)
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i64 @llvm.fshr.i64(i64 %a, i64 %a, i64 %b)
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.2 = call i64 @llvm.bswap.i64(i64 %a)
store i64 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%r.3 = call i64 @llvm.bitreverse.i64(i64 %a)
store i64 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
ret void
}

; rotl
define internal void @rotate.7(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%r.0 = call i128 @llvm.fshl.i128(i128 %a, i128 %a, i128 %b)
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i128 @llvm.fshl.i128(i128 %a, i128 %a, i128 1)
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; rotl
define internal void @rotate.8(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%r.0 = call i128 @llvm.fshl.i128(i128 %a, i128 %a, i128 7)
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i128 @llvm.fshl.i128(i128 %a, i128 %a, i128 8)
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; rotl
define internal void @rotate.9(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%r.0 = call i128 @llvm.fshl.i128(i128 %a, i128 %a, i128 16)
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i128 @llvm.fshl.i128(i128 %a, i128 %a, i128 31)
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; rotl rotr
define internal void @rotate.10(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%r.0 = call i128 @llvm.fshl.i128(i128 %a, i128 %a, i128 127)
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i128 @llvm.fshr.i128(i128 %a, i128 %a, i128 %b)
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; bswap bitreverse
define internal void @rotate.11(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%r.0 = call i128 @llvm.bswap.i128(i128 %a)
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i128 @llvm.bitreverse.i128(i128 %a)
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

define void @run_tests() {
  store i16 0, ptr addrspace(4) @pos
  call void @each(ptr @rotate.0, i16 13, i16 65535)
  call void @each(ptr @rotate.1, i16 44, i16 65535)
  call void @each(ptr @rotate.2, i16 48, i16 65535)
  call void @each(ptr @rotate.3, i16 32, i16 65535)
  call void @each(ptr @rotate.4, i16 32, i16 65535)
  call void @each(ptr @rotate.5, i16 32, i16 65535)
  call void @each(ptr @rotate.6, i16 32, i16 65535)
  call void @each(ptr @rotate.7, i16 32, i16 65535)
  call void @each(ptr @rotate.8, i16 32, i16 65535)
  call void @each(ptr @rotate.9, i16 32, i16 65535)
  call void @each(ptr @rotate.10, i16 32, i16 65535)
  call void @each(ptr @rotate.11, i16 32, i16 65535)
  ret void
}
