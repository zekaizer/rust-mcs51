; Written by corpus/ops.py --write. Each two bytes are the checksum of the results of one function. To find the
; operation that is wrong, run corpus/ops.py with its name.
; RUN: => 21 2a 64 55 f8 ff 27 3e 90 ee 42 ed 32 8b f7 56 db 7f c7 d7 4f a5 d0 20
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
@side = internal addrspace(4) global i8 0
@in = internal addrspace(4) global [512 x i8] c"\86\D0\CF\B4\A9\06\03\00\00\00\00\00\00\00\00\00\00\80\00\00\80\00\FF\FF\FF\01\00\80\2A\FE\00\80\00\00\00\00\91\0E\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\DB\85\FF\FF\00\00\00\80\00\00\00\00\00\00\00\80\FF\80\FF\FF\FF\24\00\80\00\00\00\00\00\00\00\80\E7\FF\00\80\00\00\00\80\FF\FF\FF\FF\FF\FF\FF\FF\43\39\00\00\00\00\00\00\FF\80\FF\00\FF\FF\FF\FF\43\39\00\00\00\00\00\00\FF\80\FF\00\FF\FF\FF\FF\5C\42\92\9C\44\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\5C\43\92\9C\44\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\7F\00\FF\FF\00\00\00\00\00\00\00\00\00\00\00\80\28\D6\35\69\FE\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\E1\82\FF\FF\FF\FF\FF\FF\01\80\00\00\BB\03\00\00\61\07\00\00\00\00\00\00\FF\FF\FF\FF\FF\FF\FF\FF\02\FF\00\80\02\FF\00\00\FF\FF\FF\FF\FF\FF\FF\FF\7D\16\6A\4E\F0\8C\7C\FD\00\00\00\00\00\00\00\80\4C\FF\CB\65\00\00\00\80\00\00\00\00\00\00\00\00\B4\02\00\00\00\00\00\00\00\00\00\00\00\00\00\00\57\1F\65\B8\93\B4\1B\FD\00\00\00\00\00\00\00\80\58\1F\65\B8\93\B4\1B\FD\00\00\00\00\00\00\00\80\73\74\0A\FB\11\29\9B\F9\00\00\00\80\10\FF\00\00\77\D8\9E\88\22\B8\AE\A0\0B\00\00\00\00\00\00\00\7F\00\00\80\32\80\FF\FF\80\00\00\00\FF\FF\FF\FF\02\00\FF\FF\9D\87\0C\00\D4\03\17\56\00\00\00\00\00\00\80\80\EC\FF\00\80\6D\02\00\80\00\00\00\00\96\7C\61\67\DE\8A\FE\FF\FF\FF\FF\FF\FF\FF\FF\FF\7F\FF\FF\FF\00\00\00\80\FF\FF\FF\FF\FF\FF\FF\FF\DB\00\00\00\00\00\00\00\FF\FF\FF\FF\FF\FF\FF\FF\22\11\6D\B3\FB\88\1E\00\D2\02\FF\02\79\F1\FF\FF\EC\A6\21\F7\F2\87\03\00\00\00\00\00\00\00\00\00\9A\3D\6C\DD\1B\C2\79\1B\EF\52\D8\28\68\CE\49\02\9A\3D\6C\DD\1B\C2\79\1B\EF\52\D8\28\68\CE\49\02"
@tmp = internal addrspace(4) global [54 x i8] zeroinitializer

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

; umul.over umul.checked smul.over smul.checked mul
define internal void @mul.0(ptr addrspace(4) %in) noinline {
%a = load i1, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i1, ptr addrspace(4) %p1, align 1
%p.0 = call {i1, i1} @llvm.umul.with.overflow.i1(i1 %a, i1 %b)
%o.0 = extractvalue {i1, i1} %p.0, 1
%r.0 = zext i1 %o.0 to i8
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%p.1 = call {i1, i1} @llvm.umul.with.overflow.i1(i1 %a, i1 %b)
%o.1 = extractvalue {i1, i1} %p.1, 1
%v.1 = extractvalue {i1, i1} %p.1, 0
%r.1 = select i1 %o.1, i1 1, i1 %v.1
store i1 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%p.2 = call {i1, i1} @llvm.smul.with.overflow.i1(i1 %a, i1 %b)
%o.2 = extractvalue {i1, i1} %p.2, 1
%r.2 = zext i1 %o.2 to i8
store i8 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 2), align 1
%p.3 = call {i1, i1} @llvm.smul.with.overflow.i1(i1 %a, i1 %b)
%o.3 = extractvalue {i1, i1} %p.3, 1
%v.3 = extractvalue {i1, i1} %p.3, 0
%r.3 = select i1 %o.3, i1 1, i1 %v.3
store i1 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 3), align 1
%r.4 = mul i1 %a, %b
store i1 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
ret void
}

; umul.over umul.checked smul.over smul.checked mul umul.wide umul.high smul.wide smul.high
define internal void @mul.1(ptr addrspace(4) %in) noinline {
%a = load i8, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i8, ptr addrspace(4) %p1, align 1
%p.0 = call {i8, i1} @llvm.umul.with.overflow.i8(i8 %a, i8 %b)
%o.0 = extractvalue {i8, i1} %p.0, 1
%r.0 = zext i1 %o.0 to i8
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%p.1 = call {i8, i1} @llvm.umul.with.overflow.i8(i8 %a, i8 %b)
%o.1 = extractvalue {i8, i1} %p.1, 1
%v.1 = extractvalue {i8, i1} %p.1, 0
%r.1 = select i1 %o.1, i8 1, i8 %v.1
store i8 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%p.2 = call {i8, i1} @llvm.smul.with.overflow.i8(i8 %a, i8 %b)
%o.2 = extractvalue {i8, i1} %p.2, 1
%r.2 = zext i1 %o.2 to i8
store i8 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 2), align 1
%p.3 = call {i8, i1} @llvm.smul.with.overflow.i8(i8 %a, i8 %b)
%o.3 = extractvalue {i8, i1} %p.3, 1
%v.3 = extractvalue {i8, i1} %p.3, 0
%r.3 = select i1 %o.3, i8 1, i8 %v.3
store i8 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 3), align 1
%r.4 = mul i8 %a, %b
store i8 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
%r.5 = mul i8 %a, 3
store i8 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 5), align 1
%r.6 = mul i8 %a, 16
store i8 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 6), align 1
%r.7 = mul i8 %a, 85
store i8 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 7), align 1
%r.8 = mul i8 %a, -10
store i8 %r.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%x.9 = zext i8 %a to i16
%y.9 = zext i8 %b to i16
%r.9 = mul i16 %x.9, %y.9
store i16 %r.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 9), align 1
%x.10 = zext i8 %a to i16
%y.10 = zext i8 %b to i16
%m.10 = mul i16 %x.10, %y.10
%h.10 = lshr i16 %m.10, 8
%r.10 = trunc i16 %h.10 to i8
store i8 %r.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 11), align 1
%x.11 = sext i8 %a to i16
%y.11 = sext i8 %b to i16
%r.11 = mul i16 %x.11, %y.11
store i16 %r.11, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 12), align 1
%x.12 = sext i8 %a to i16
%y.12 = sext i8 %b to i16
%m.12 = mul i16 %x.12, %y.12
%h.12 = lshr i16 %m.12, 8
%r.12 = trunc i16 %h.12 to i8
store i8 %r.12, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 14), align 1
ret void
}

; umul.over umul.checked smul.over smul.checked mul umul.wide umul.high smul.wide smul.high
define internal void @mul.2(ptr addrspace(4) %in) noinline {
%a = load i16, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i16, ptr addrspace(4) %p1, align 1
%p.0 = call {i16, i1} @llvm.umul.with.overflow.i16(i16 %a, i16 %b)
%o.0 = extractvalue {i16, i1} %p.0, 1
%r.0 = zext i1 %o.0 to i8
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%p.1 = call {i16, i1} @llvm.umul.with.overflow.i16(i16 %a, i16 %b)
%o.1 = extractvalue {i16, i1} %p.1, 1
%v.1 = extractvalue {i16, i1} %p.1, 0
%r.1 = select i1 %o.1, i16 1, i16 %v.1
store i16 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%p.2 = call {i16, i1} @llvm.smul.with.overflow.i16(i16 %a, i16 %b)
%o.2 = extractvalue {i16, i1} %p.2, 1
%r.2 = zext i1 %o.2 to i8
store i8 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 3), align 1
%p.3 = call {i16, i1} @llvm.smul.with.overflow.i16(i16 %a, i16 %b)
%o.3 = extractvalue {i16, i1} %p.3, 1
%v.3 = extractvalue {i16, i1} %p.3, 0
%r.3 = select i1 %o.3, i16 1, i16 %v.3
store i16 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
%r.4 = mul i16 %a, %b
store i16 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 6), align 1
%r.5 = mul i16 %a, 3
store i16 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.6 = mul i16 %a, 16
store i16 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 10), align 1
%r.7 = mul i16 %a, 85
store i16 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 12), align 1
%r.8 = mul i16 %a, -10
store i16 %r.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 14), align 1
%x.9 = zext i16 %a to i32
%y.9 = zext i16 %b to i32
%r.9 = mul i32 %x.9, %y.9
store i32 %r.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%x.10 = zext i16 %a to i32
%y.10 = zext i16 %b to i32
%m.10 = mul i32 %x.10, %y.10
%h.10 = lshr i32 %m.10, 16
%r.10 = trunc i32 %h.10 to i16
store i16 %r.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 20), align 1
%x.11 = sext i16 %a to i32
%y.11 = sext i16 %b to i32
%r.11 = mul i32 %x.11, %y.11
store i32 %r.11, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 22), align 1
%x.12 = sext i16 %a to i32
%y.12 = sext i16 %b to i32
%m.12 = mul i32 %x.12, %y.12
%h.12 = lshr i32 %m.12, 16
%r.12 = trunc i32 %h.12 to i16
store i16 %r.12, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 26), align 1
ret void
}

; umul.over umul.checked smul.over smul.checked mul umul.wide umul.high smul.wide smul.high
define internal void @mul.3(ptr addrspace(4) %in) noinline {
%a = load i32, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i32, ptr addrspace(4) %p1, align 1
%p.0 = call {i32, i1} @llvm.umul.with.overflow.i32(i32 %a, i32 %b)
%o.0 = extractvalue {i32, i1} %p.0, 1
%r.0 = zext i1 %o.0 to i8
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%p.1 = call {i32, i1} @llvm.umul.with.overflow.i32(i32 %a, i32 %b)
%o.1 = extractvalue {i32, i1} %p.1, 1
%v.1 = extractvalue {i32, i1} %p.1, 0
%r.1 = select i1 %o.1, i32 1, i32 %v.1
store i32 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%p.2 = call {i32, i1} @llvm.smul.with.overflow.i32(i32 %a, i32 %b)
%o.2 = extractvalue {i32, i1} %p.2, 1
%r.2 = zext i1 %o.2 to i8
store i8 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 5), align 1
%p.3 = call {i32, i1} @llvm.smul.with.overflow.i32(i32 %a, i32 %b)
%o.3 = extractvalue {i32, i1} %p.3, 1
%v.3 = extractvalue {i32, i1} %p.3, 0
%r.3 = select i1 %o.3, i32 1, i32 %v.3
store i32 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 6), align 1
%r.4 = mul i32 %a, %b
store i32 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 10), align 1
%r.5 = mul i32 %a, 3
store i32 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 14), align 1
%r.6 = mul i32 %a, 16
store i32 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 18), align 1
%r.7 = mul i32 %a, 85
store i32 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 22), align 1
%r.8 = mul i32 %a, -10
store i32 %r.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 26), align 1
%x.9 = zext i32 %a to i64
%y.9 = zext i32 %b to i64
%r.9 = mul i64 %x.9, %y.9
store i64 %r.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 30), align 1
%x.10 = zext i32 %a to i64
%y.10 = zext i32 %b to i64
%m.10 = mul i64 %x.10, %y.10
%h.10 = lshr i64 %m.10, 32
%r.10 = trunc i64 %h.10 to i32
store i32 %r.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 38), align 1
%x.11 = sext i32 %a to i64
%y.11 = sext i32 %b to i64
%r.11 = mul i64 %x.11, %y.11
store i64 %r.11, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 42), align 1
%x.12 = sext i32 %a to i64
%y.12 = sext i32 %b to i64
%m.12 = mul i64 %x.12, %y.12
%h.12 = lshr i64 %m.12, 32
%r.12 = trunc i64 %h.12 to i32
store i32 %r.12, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 50), align 1
ret void
}

; umul.over umul.checked smul.over smul.checked mul
define internal void @mul.4(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i64, ptr addrspace(4) %p1, align 1
%p.0 = call {i64, i1} @llvm.umul.with.overflow.i64(i64 %a, i64 %b)
%o.0 = extractvalue {i64, i1} %p.0, 1
%r.0 = zext i1 %o.0 to i8
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%p.1 = call {i64, i1} @llvm.umul.with.overflow.i64(i64 %a, i64 %b)
%o.1 = extractvalue {i64, i1} %p.1, 1
%v.1 = extractvalue {i64, i1} %p.1, 0
%r.1 = select i1 %o.1, i64 1, i64 %v.1
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%p.2 = call {i64, i1} @llvm.smul.with.overflow.i64(i64 %a, i64 %b)
%o.2 = extractvalue {i64, i1} %p.2, 1
%r.2 = zext i1 %o.2 to i8
store i8 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 9), align 1
%p.3 = call {i64, i1} @llvm.smul.with.overflow.i64(i64 %a, i64 %b)
%o.3 = extractvalue {i64, i1} %p.3, 1
%v.3 = extractvalue {i64, i1} %p.3, 0
%r.3 = select i1 %o.3, i64 1, i64 %v.3
store i64 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 10), align 1
%r.4 = mul i64 %a, %b
store i64 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 18), align 1
%r.5 = mul i64 %a, 3
store i64 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 26), align 1
ret void
}

; umul.over umul.checked smul.over smul.checked
define internal void @mul.5(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%p.0 = call {i128, i1} @llvm.umul.with.overflow.i128(i128 %a, i128 %b)
%o.0 = extractvalue {i128, i1} %p.0, 1
%r.0 = zext i1 %o.0 to i8
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%p.1 = call {i128, i1} @llvm.umul.with.overflow.i128(i128 %a, i128 %b)
%o.1 = extractvalue {i128, i1} %p.1, 1
%v.1 = extractvalue {i128, i1} %p.1, 0
%r.1 = select i1 %o.1, i128 1, i128 %v.1
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%p.2 = call {i128, i1} @llvm.smul.with.overflow.i128(i128 %a, i128 %b)
%o.2 = extractvalue {i128, i1} %p.2, 1
%r.2 = zext i1 %o.2 to i8
store i8 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 17), align 1
%p.3 = call {i128, i1} @llvm.smul.with.overflow.i128(i128 %a, i128 %b)
%o.3 = extractvalue {i128, i1} %p.3, 1
%v.3 = extractvalue {i128, i1} %p.3, 0
%r.3 = select i1 %o.3, i128 1, i128 %v.3
store i128 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 18), align 1
ret void
}

; mul umul.wide
define internal void @mul.6(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i64, ptr addrspace(4) %p1, align 1
%r.0 = mul i64 %a, 16
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = mul i64 %a, 85
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.2 = mul i64 %a, -10
store i64 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%x.3 = zext i64 %a to i128
%y.3 = zext i64 %b to i128
%r.3 = mul i128 %x.3, %y.3
store i128 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
ret void
}

; mul
define internal void @mul.7(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%r.0 = mul i128 %a, %b
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = mul i128 %a, 3
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; mul
define internal void @mul.8(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%r.0 = mul i128 %a, 16
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = mul i128 %a, 85
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; mul
define internal void @mul.9(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%r.0 = mul i128 %a, -10
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
ret void
}

; umul.high smul.wide
define internal void @mul.10(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i64, ptr addrspace(4) %p1, align 1
%x.0 = zext i64 %a to i128
%y.0 = zext i64 %b to i128
%m.0 = mul i128 %x.0, %y.0
%h.0 = lshr i128 %m.0, 64
%r.0 = trunc i128 %h.0 to i64
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%x.1 = sext i64 %a to i128
%y.1 = sext i64 %b to i128
%r.1 = mul i128 %x.1, %y.1
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
ret void
}

; smul.high
define internal void @mul.11(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i64, ptr addrspace(4) %p1, align 1
%x.0 = sext i64 %a to i128
%y.0 = sext i64 %b to i128
%m.0 = mul i128 %x.0, %y.0
%h.0 = lshr i128 %m.0, 64
%r.0 = trunc i128 %h.0 to i64
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
ret void
}

define void @run_tests() {
  store i16 0, ptr addrspace(4) @pos
  call void @each(ptr @mul.0, i16 5, i16 65535)
  call void @each(ptr @mul.1, i16 15, i16 65535)
  call void @each(ptr @mul.2, i16 28, i16 65535)
  call void @each(ptr @mul.3, i16 54, i16 65535)
  call void @each(ptr @mul.4, i16 34, i16 65535)
  call void @each(ptr @mul.5, i16 34, i16 65535)
  call void @each(ptr @mul.6, i16 40, i16 65535)
  call void @each(ptr @mul.7, i16 32, i16 65535)
  call void @each(ptr @mul.8, i16 32, i16 65535)
  call void @each(ptr @mul.9, i16 16, i16 65535)
  call void @each(ptr @mul.10, i16 24, i16 65535)
  call void @each(ptr @mul.11, i16 8, i16 65535)
  ret void
}
