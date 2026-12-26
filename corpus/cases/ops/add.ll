; Written by corpus/ops.py --write. Each two bytes are the checksum of the results of one function. To find the
; operation that is wrong, run corpus/ops.py with its name.
; RUN: => 5d b3 88 28 57 e2 45 34 6e 63 36 ef f8 e4 3c cb ba 45 a8 ad d4 50 13 ee c8 be 81 16 60 d4 f5 d2
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
@side = internal addrspace(4) global i8 0
@in = internal addrspace(4) global [512 x i8] c"\5E\77\C5\FF\FF\FF\FF\FF\73\80\12\05\00\00\00\00\98\38\4F\02\00\00\00\00\FF\FF\FF\FF\FF\FF\FF\FF\AF\80\02\80\7F\80\FF\A3\00\00\00\00\00\00\00\80\00\01\02\FF\FF\FF\FF\FF\00\00\00\00\00\00\00\00\0F\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\80\FF\FF\FF\FF\FF\FF\FF\FF\9D\B8\8E\63\0A\61\03\9F\3D\3D\47\0B\00\00\00\00\17\F8\FF\FF\FF\FF\FF\FF\30\00\00\00\00\00\00\00\45\01\BA\55\E4\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\80\FF\FF\00\00\00\80\FF\FF\FF\FF\FF\FF\FF\FF\01\00\00\00\00\00\00\80\00\00\00\00\00\00\00\00\4F\A0\17\2E\CA\00\00\00\FF\FF\FF\FF\FF\FF\FF\FF\01\FF\FF\FF\FF\FF\FF\FF\00\00\00\00\00\00\00\00\CD\FF\FF\FF\00\00\00\00\00\00\00\00\00\00\00\80\C6\FF\10\DB\00\00\00\00\48\A3\2D\83\E5\37\EF\F8\C5\FF\10\DB\00\00\00\00\48\A3\2D\83\E5\37\EF\F8\78\81\E3\82\00\00\00\00\00\00\00\00\00\00\00\00\79\81\E3\82\00\00\00\00\00\00\00\00\00\00\00\00\78\18\00\00\00\00\00\00\00\00\00\00\00\00\00\80\D0\3B\92\6C\E0\20\73\0A\F2\74\09\43\3A\01\00\00\01\00\80\80\00\00\00\80\00\00\00\00\00\00\00\00\20\00\00\00\00\00\00\00\FC\55\EB\23\F8\FD\FF\FF\7D\58\A5\AC\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\7D\59\A5\AC\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\FF\10\80\7F\01\13\58\62\00\89\80\10\FF\B2\E2\C1\B4\10\81\7F\01\13\58\62\00\89\80\10\FF\B2\E2\C1\B4\53\EC\FF\FF\FF\FF\FF\FF\00\00\00\00\00\00\00\00\D3\69\26\CC\E6\33\DD\51\23\65\71\4F\E0\FF\FF\FF\47\80\FF\80\00\00\00\00\00\00\00\00\00\00\00\00\46\80\FF\80\00\00\00\00\00\00\00\00\00\00\00\00\37\31\04\00\00\00\00\00\00\00\00\00\00\00\00\00\C3\94\68\18\DD\75\FA\FF\00\00\00\00\00\00\00\00"
@tmp = internal addrspace(4) global [64 x i8] zeroinitializer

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

; add sub and or xor neg not uadd.sat usub.sat sadd.sat ssub.sat uadd.over uadd.checked usub.over usub.checked sadd.over sadd.checked ssub.over ssub.checked
define internal void @add.0(ptr addrspace(4) %in) noinline {
%a = load i1, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i1, ptr addrspace(4) %p1, align 1
%r.0 = add i1 %a, %b
store i1 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = sub i1 %a, %b
store i1 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%r.2 = and i1 %a, %b
store i1 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 2), align 1
%r.3 = or i1 %a, %b
store i1 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 3), align 1
%r.4 = xor i1 %a, %b
store i1 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
%r.5 = sub i1 0, %a
store i1 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 5), align 1
%r.6 = xor i1 %a, -1
store i1 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 6), align 1
%r.7 = call i1 @llvm.uadd.sat.i1(i1 %a, i1 %b)
store i1 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 7), align 1
%r.8 = call i1 @llvm.usub.sat.i1(i1 %a, i1 %b)
store i1 %r.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.9 = call i1 @llvm.sadd.sat.i1(i1 %a, i1 %b)
store i1 %r.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 9), align 1
%r.10 = call i1 @llvm.ssub.sat.i1(i1 %a, i1 %b)
store i1 %r.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 10), align 1
%p.11 = call {i1, i1} @llvm.uadd.with.overflow.i1(i1 %a, i1 %b)
%o.11 = extractvalue {i1, i1} %p.11, 1
%r.11 = zext i1 %o.11 to i8
store i8 %r.11, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 11), align 1
%p.12 = call {i1, i1} @llvm.uadd.with.overflow.i1(i1 %a, i1 %b)
%o.12 = extractvalue {i1, i1} %p.12, 1
%v.12 = extractvalue {i1, i1} %p.12, 0
%r.12 = select i1 %o.12, i1 1, i1 %v.12
store i1 %r.12, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 12), align 1
%p.13 = call {i1, i1} @llvm.usub.with.overflow.i1(i1 %a, i1 %b)
%o.13 = extractvalue {i1, i1} %p.13, 1
%r.13 = zext i1 %o.13 to i8
store i8 %r.13, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 13), align 1
%p.14 = call {i1, i1} @llvm.usub.with.overflow.i1(i1 %a, i1 %b)
%o.14 = extractvalue {i1, i1} %p.14, 1
%v.14 = extractvalue {i1, i1} %p.14, 0
%r.14 = select i1 %o.14, i1 1, i1 %v.14
store i1 %r.14, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 14), align 1
%p.15 = call {i1, i1} @llvm.sadd.with.overflow.i1(i1 %a, i1 %b)
%o.15 = extractvalue {i1, i1} %p.15, 1
%r.15 = zext i1 %o.15 to i8
store i8 %r.15, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 15), align 1
%p.16 = call {i1, i1} @llvm.sadd.with.overflow.i1(i1 %a, i1 %b)
%o.16 = extractvalue {i1, i1} %p.16, 1
%v.16 = extractvalue {i1, i1} %p.16, 0
%r.16 = select i1 %o.16, i1 1, i1 %v.16
store i1 %r.16, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%p.17 = call {i1, i1} @llvm.ssub.with.overflow.i1(i1 %a, i1 %b)
%o.17 = extractvalue {i1, i1} %p.17, 1
%r.17 = zext i1 %o.17 to i8
store i8 %r.17, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 17), align 1
%p.18 = call {i1, i1} @llvm.ssub.with.overflow.i1(i1 %a, i1 %b)
%o.18 = extractvalue {i1, i1} %p.18, 1
%v.18 = extractvalue {i1, i1} %p.18, 0
%r.18 = select i1 %o.18, i1 1, i1 %v.18
store i1 %r.18, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 18), align 1
ret void
}

; add sub and or xor neg not uadd.sat usub.sat sadd.sat ssub.sat uadd.over uadd.checked usub.over usub.checked sadd.over sadd.checked ssub.over ssub.checked
define internal void @add.1(ptr addrspace(4) %in) noinline {
%a = load i8, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i8, ptr addrspace(4) %p1, align 1
%r.0 = add i8 %a, %b
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = sub i8 %a, %b
store i8 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%r.2 = and i8 %a, %b
store i8 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 2), align 1
%r.3 = or i8 %a, %b
store i8 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 3), align 1
%r.4 = xor i8 %a, %b
store i8 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
%r.5 = sub i8 0, %a
store i8 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 5), align 1
%r.6 = xor i8 %a, -1
store i8 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 6), align 1
%r.7 = call i8 @llvm.uadd.sat.i8(i8 %a, i8 %b)
store i8 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 7), align 1
%r.8 = call i8 @llvm.usub.sat.i8(i8 %a, i8 %b)
store i8 %r.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.9 = call i8 @llvm.sadd.sat.i8(i8 %a, i8 %b)
store i8 %r.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 9), align 1
%r.10 = call i8 @llvm.ssub.sat.i8(i8 %a, i8 %b)
store i8 %r.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 10), align 1
%p.11 = call {i8, i1} @llvm.uadd.with.overflow.i8(i8 %a, i8 %b)
%o.11 = extractvalue {i8, i1} %p.11, 1
%r.11 = zext i1 %o.11 to i8
store i8 %r.11, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 11), align 1
%p.12 = call {i8, i1} @llvm.uadd.with.overflow.i8(i8 %a, i8 %b)
%o.12 = extractvalue {i8, i1} %p.12, 1
%v.12 = extractvalue {i8, i1} %p.12, 0
%r.12 = select i1 %o.12, i8 1, i8 %v.12
store i8 %r.12, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 12), align 1
%p.13 = call {i8, i1} @llvm.usub.with.overflow.i8(i8 %a, i8 %b)
%o.13 = extractvalue {i8, i1} %p.13, 1
%r.13 = zext i1 %o.13 to i8
store i8 %r.13, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 13), align 1
%p.14 = call {i8, i1} @llvm.usub.with.overflow.i8(i8 %a, i8 %b)
%o.14 = extractvalue {i8, i1} %p.14, 1
%v.14 = extractvalue {i8, i1} %p.14, 0
%r.14 = select i1 %o.14, i8 1, i8 %v.14
store i8 %r.14, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 14), align 1
%p.15 = call {i8, i1} @llvm.sadd.with.overflow.i8(i8 %a, i8 %b)
%o.15 = extractvalue {i8, i1} %p.15, 1
%r.15 = zext i1 %o.15 to i8
store i8 %r.15, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 15), align 1
%p.16 = call {i8, i1} @llvm.sadd.with.overflow.i8(i8 %a, i8 %b)
%o.16 = extractvalue {i8, i1} %p.16, 1
%v.16 = extractvalue {i8, i1} %p.16, 0
%r.16 = select i1 %o.16, i8 1, i8 %v.16
store i8 %r.16, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%p.17 = call {i8, i1} @llvm.ssub.with.overflow.i8(i8 %a, i8 %b)
%o.17 = extractvalue {i8, i1} %p.17, 1
%r.17 = zext i1 %o.17 to i8
store i8 %r.17, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 17), align 1
%p.18 = call {i8, i1} @llvm.ssub.with.overflow.i8(i8 %a, i8 %b)
%o.18 = extractvalue {i8, i1} %p.18, 1
%v.18 = extractvalue {i8, i1} %p.18, 0
%r.18 = select i1 %o.18, i8 1, i8 %v.18
store i8 %r.18, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 18), align 1
ret void
}

; add sub and or xor neg not uadd.sat usub.sat sadd.sat ssub.sat uadd.over uadd.checked usub.over usub.checked sadd.over sadd.checked ssub.over ssub.checked
define internal void @add.2(ptr addrspace(4) %in) noinline {
%a = load i16, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i16, ptr addrspace(4) %p1, align 1
%r.0 = add i16 %a, %b
store i16 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = sub i16 %a, %b
store i16 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 2), align 1
%r.2 = and i16 %a, %b
store i16 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
%r.3 = or i16 %a, %b
store i16 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 6), align 1
%r.4 = xor i16 %a, %b
store i16 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.5 = sub i16 0, %a
store i16 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 10), align 1
%r.6 = xor i16 %a, -1
store i16 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 12), align 1
%r.7 = call i16 @llvm.uadd.sat.i16(i16 %a, i16 %b)
store i16 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 14), align 1
%r.8 = call i16 @llvm.usub.sat.i16(i16 %a, i16 %b)
store i16 %r.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%r.9 = call i16 @llvm.sadd.sat.i16(i16 %a, i16 %b)
store i16 %r.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 18), align 1
%r.10 = call i16 @llvm.ssub.sat.i16(i16 %a, i16 %b)
store i16 %r.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 20), align 1
%p.11 = call {i16, i1} @llvm.uadd.with.overflow.i16(i16 %a, i16 %b)
%o.11 = extractvalue {i16, i1} %p.11, 1
%r.11 = zext i1 %o.11 to i8
store i8 %r.11, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 22), align 1
%p.12 = call {i16, i1} @llvm.uadd.with.overflow.i16(i16 %a, i16 %b)
%o.12 = extractvalue {i16, i1} %p.12, 1
%v.12 = extractvalue {i16, i1} %p.12, 0
%r.12 = select i1 %o.12, i16 1, i16 %v.12
store i16 %r.12, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 23), align 1
%p.13 = call {i16, i1} @llvm.usub.with.overflow.i16(i16 %a, i16 %b)
%o.13 = extractvalue {i16, i1} %p.13, 1
%r.13 = zext i1 %o.13 to i8
store i8 %r.13, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 25), align 1
%p.14 = call {i16, i1} @llvm.usub.with.overflow.i16(i16 %a, i16 %b)
%o.14 = extractvalue {i16, i1} %p.14, 1
%v.14 = extractvalue {i16, i1} %p.14, 0
%r.14 = select i1 %o.14, i16 1, i16 %v.14
store i16 %r.14, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 26), align 1
%p.15 = call {i16, i1} @llvm.sadd.with.overflow.i16(i16 %a, i16 %b)
%o.15 = extractvalue {i16, i1} %p.15, 1
%r.15 = zext i1 %o.15 to i8
store i8 %r.15, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 28), align 1
%p.16 = call {i16, i1} @llvm.sadd.with.overflow.i16(i16 %a, i16 %b)
%o.16 = extractvalue {i16, i1} %p.16, 1
%v.16 = extractvalue {i16, i1} %p.16, 0
%r.16 = select i1 %o.16, i16 1, i16 %v.16
store i16 %r.16, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 29), align 1
%p.17 = call {i16, i1} @llvm.ssub.with.overflow.i16(i16 %a, i16 %b)
%o.17 = extractvalue {i16, i1} %p.17, 1
%r.17 = zext i1 %o.17 to i8
store i8 %r.17, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 31), align 1
%p.18 = call {i16, i1} @llvm.ssub.with.overflow.i16(i16 %a, i16 %b)
%o.18 = extractvalue {i16, i1} %p.18, 1
%v.18 = extractvalue {i16, i1} %p.18, 0
%r.18 = select i1 %o.18, i16 1, i16 %v.18
store i16 %r.18, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 32), align 1
ret void
}

; add sub and or xor neg not uadd.sat usub.sat sadd.sat ssub.sat uadd.over uadd.checked usub.over usub.checked sadd.over sadd.checked ssub.over ssub.checked
define internal void @add.3(ptr addrspace(4) %in) noinline {
%a = load i32, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i32, ptr addrspace(4) %p1, align 1
%r.0 = add i32 %a, %b
store i32 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = sub i32 %a, %b
store i32 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
%r.2 = and i32 %a, %b
store i32 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.3 = or i32 %a, %b
store i32 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 12), align 1
%r.4 = xor i32 %a, %b
store i32 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%r.5 = sub i32 0, %a
store i32 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 20), align 1
%r.6 = xor i32 %a, -1
store i32 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
%r.7 = call i32 @llvm.uadd.sat.i32(i32 %a, i32 %b)
store i32 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 28), align 1
%r.8 = call i32 @llvm.usub.sat.i32(i32 %a, i32 %b)
store i32 %r.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 32), align 1
%r.9 = call i32 @llvm.sadd.sat.i32(i32 %a, i32 %b)
store i32 %r.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 36), align 1
%r.10 = call i32 @llvm.ssub.sat.i32(i32 %a, i32 %b)
store i32 %r.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 40), align 1
%p.11 = call {i32, i1} @llvm.uadd.with.overflow.i32(i32 %a, i32 %b)
%o.11 = extractvalue {i32, i1} %p.11, 1
%r.11 = zext i1 %o.11 to i8
store i8 %r.11, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 44), align 1
%p.12 = call {i32, i1} @llvm.uadd.with.overflow.i32(i32 %a, i32 %b)
%o.12 = extractvalue {i32, i1} %p.12, 1
%v.12 = extractvalue {i32, i1} %p.12, 0
%r.12 = select i1 %o.12, i32 1, i32 %v.12
store i32 %r.12, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 45), align 1
%p.13 = call {i32, i1} @llvm.usub.with.overflow.i32(i32 %a, i32 %b)
%o.13 = extractvalue {i32, i1} %p.13, 1
%r.13 = zext i1 %o.13 to i8
store i8 %r.13, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 49), align 1
%p.14 = call {i32, i1} @llvm.usub.with.overflow.i32(i32 %a, i32 %b)
%o.14 = extractvalue {i32, i1} %p.14, 1
%v.14 = extractvalue {i32, i1} %p.14, 0
%r.14 = select i1 %o.14, i32 1, i32 %v.14
store i32 %r.14, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 50), align 1
%p.15 = call {i32, i1} @llvm.sadd.with.overflow.i32(i32 %a, i32 %b)
%o.15 = extractvalue {i32, i1} %p.15, 1
%r.15 = zext i1 %o.15 to i8
store i8 %r.15, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 54), align 1
%p.16 = call {i32, i1} @llvm.sadd.with.overflow.i32(i32 %a, i32 %b)
%o.16 = extractvalue {i32, i1} %p.16, 1
%v.16 = extractvalue {i32, i1} %p.16, 0
%r.16 = select i1 %o.16, i32 1, i32 %v.16
store i32 %r.16, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 55), align 1
%p.17 = call {i32, i1} @llvm.ssub.with.overflow.i32(i32 %a, i32 %b)
%o.17 = extractvalue {i32, i1} %p.17, 1
%r.17 = zext i1 %o.17 to i8
store i8 %r.17, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 59), align 1
%p.18 = call {i32, i1} @llvm.ssub.with.overflow.i32(i32 %a, i32 %b)
%o.18 = extractvalue {i32, i1} %p.18, 1
%v.18 = extractvalue {i32, i1} %p.18, 0
%r.18 = select i1 %o.18, i32 1, i32 %v.18
store i32 %r.18, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 60), align 1
ret void
}

; add sub and or
define internal void @add.4(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i64, ptr addrspace(4) %p1, align 1
%r.0 = add i64 %a, %b
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = sub i64 %a, %b
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.2 = and i64 %a, %b
store i64 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%r.3 = or i64 %a, %b
store i64 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
ret void
}

; add sub
define internal void @add.5(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%r.0 = add i128 %a, %b
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = sub i128 %a, %b
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; and or
define internal void @add.6(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%r.0 = and i128 %a, %b
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = or i128 %a, %b
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; xor neg not uadd.sat
define internal void @add.7(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i64, ptr addrspace(4) %p1, align 1
%r.0 = xor i64 %a, %b
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = sub i64 0, %a
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.2 = xor i64 %a, -1
store i64 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%r.3 = call i64 @llvm.uadd.sat.i64(i64 %a, i64 %b)
store i64 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
ret void
}

; xor neg
define internal void @add.8(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%r.0 = xor i128 %a, %b
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = sub i128 0, %a
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; not uadd.sat
define internal void @add.9(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%r.0 = xor i128 %a, -1
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i128 @llvm.uadd.sat.i128(i128 %a, i128 %b)
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; usub.sat sadd.sat ssub.sat uadd.over uadd.checked
define internal void @add.10(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i64, ptr addrspace(4) %p1, align 1
%r.0 = call i64 @llvm.usub.sat.i64(i64 %a, i64 %b)
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i64 @llvm.sadd.sat.i64(i64 %a, i64 %b)
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.2 = call i64 @llvm.ssub.sat.i64(i64 %a, i64 %b)
store i64 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%p.3 = call {i64, i1} @llvm.uadd.with.overflow.i64(i64 %a, i64 %b)
%o.3 = extractvalue {i64, i1} %p.3, 1
%r.3 = zext i1 %o.3 to i8
store i8 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
%p.4 = call {i64, i1} @llvm.uadd.with.overflow.i64(i64 %a, i64 %b)
%o.4 = extractvalue {i64, i1} %p.4, 1
%v.4 = extractvalue {i64, i1} %p.4, 0
%r.4 = select i1 %o.4, i64 1, i64 %v.4
store i64 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 25), align 1
ret void
}

; usub.sat sadd.sat
define internal void @add.11(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%r.0 = call i128 @llvm.usub.sat.i128(i128 %a, i128 %b)
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i128 @llvm.sadd.sat.i128(i128 %a, i128 %b)
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; ssub.sat uadd.over uadd.checked
define internal void @add.12(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%r.0 = call i128 @llvm.ssub.sat.i128(i128 %a, i128 %b)
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%p.1 = call {i128, i1} @llvm.uadd.with.overflow.i128(i128 %a, i128 %b)
%o.1 = extractvalue {i128, i1} %p.1, 1
%r.1 = zext i1 %o.1 to i8
store i8 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%p.2 = call {i128, i1} @llvm.uadd.with.overflow.i128(i128 %a, i128 %b)
%o.2 = extractvalue {i128, i1} %p.2, 1
%v.2 = extractvalue {i128, i1} %p.2, 0
%r.2 = select i1 %o.2, i128 1, i128 %v.2
store i128 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 17), align 1
ret void
}

; usub.over usub.checked sadd.over sadd.checked ssub.over ssub.checked
define internal void @add.13(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i64, ptr addrspace(4) %p1, align 1
%p.0 = call {i64, i1} @llvm.usub.with.overflow.i64(i64 %a, i64 %b)
%o.0 = extractvalue {i64, i1} %p.0, 1
%r.0 = zext i1 %o.0 to i8
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%p.1 = call {i64, i1} @llvm.usub.with.overflow.i64(i64 %a, i64 %b)
%o.1 = extractvalue {i64, i1} %p.1, 1
%v.1 = extractvalue {i64, i1} %p.1, 0
%r.1 = select i1 %o.1, i64 1, i64 %v.1
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%p.2 = call {i64, i1} @llvm.sadd.with.overflow.i64(i64 %a, i64 %b)
%o.2 = extractvalue {i64, i1} %p.2, 1
%r.2 = zext i1 %o.2 to i8
store i8 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 9), align 1
%p.3 = call {i64, i1} @llvm.sadd.with.overflow.i64(i64 %a, i64 %b)
%o.3 = extractvalue {i64, i1} %p.3, 1
%v.3 = extractvalue {i64, i1} %p.3, 0
%r.3 = select i1 %o.3, i64 1, i64 %v.3
store i64 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 10), align 1
%p.4 = call {i64, i1} @llvm.ssub.with.overflow.i64(i64 %a, i64 %b)
%o.4 = extractvalue {i64, i1} %p.4, 1
%r.4 = zext i1 %o.4 to i8
store i8 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 18), align 1
%p.5 = call {i64, i1} @llvm.ssub.with.overflow.i64(i64 %a, i64 %b)
%o.5 = extractvalue {i64, i1} %p.5, 1
%v.5 = extractvalue {i64, i1} %p.5, 0
%r.5 = select i1 %o.5, i64 1, i64 %v.5
store i64 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 19), align 1
ret void
}

; usub.over usub.checked sadd.over sadd.checked
define internal void @add.14(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%p.0 = call {i128, i1} @llvm.usub.with.overflow.i128(i128 %a, i128 %b)
%o.0 = extractvalue {i128, i1} %p.0, 1
%r.0 = zext i1 %o.0 to i8
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%p.1 = call {i128, i1} @llvm.usub.with.overflow.i128(i128 %a, i128 %b)
%o.1 = extractvalue {i128, i1} %p.1, 1
%v.1 = extractvalue {i128, i1} %p.1, 0
%r.1 = select i1 %o.1, i128 1, i128 %v.1
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%p.2 = call {i128, i1} @llvm.sadd.with.overflow.i128(i128 %a, i128 %b)
%o.2 = extractvalue {i128, i1} %p.2, 1
%r.2 = zext i1 %o.2 to i8
store i8 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 17), align 1
%p.3 = call {i128, i1} @llvm.sadd.with.overflow.i128(i128 %a, i128 %b)
%o.3 = extractvalue {i128, i1} %p.3, 1
%v.3 = extractvalue {i128, i1} %p.3, 0
%r.3 = select i1 %o.3, i128 1, i128 %v.3
store i128 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 18), align 1
ret void
}

; ssub.over ssub.checked
define internal void @add.15(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load i128, ptr addrspace(4) %p1, align 1
%p.0 = call {i128, i1} @llvm.ssub.with.overflow.i128(i128 %a, i128 %b)
%o.0 = extractvalue {i128, i1} %p.0, 1
%r.0 = zext i1 %o.0 to i8
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%p.1 = call {i128, i1} @llvm.ssub.with.overflow.i128(i128 %a, i128 %b)
%o.1 = extractvalue {i128, i1} %p.1, 1
%v.1 = extractvalue {i128, i1} %p.1, 0
%r.1 = select i1 %o.1, i128 1, i128 %v.1
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
ret void
}

define void @run_tests() {
  store i16 0, ptr addrspace(4) @pos
  call void @each(ptr @add.0, i16 19, i16 65535)
  call void @each(ptr @add.1, i16 19, i16 65535)
  call void @each(ptr @add.2, i16 34, i16 65535)
  call void @each(ptr @add.3, i16 64, i16 65535)
  call void @each(ptr @add.4, i16 32, i16 65535)
  call void @each(ptr @add.5, i16 32, i16 65535)
  call void @each(ptr @add.6, i16 32, i16 65535)
  call void @each(ptr @add.7, i16 32, i16 65535)
  call void @each(ptr @add.8, i16 32, i16 65535)
  call void @each(ptr @add.9, i16 32, i16 65535)
  call void @each(ptr @add.10, i16 33, i16 65535)
  call void @each(ptr @add.11, i16 32, i16 65535)
  call void @each(ptr @add.12, i16 33, i16 65535)
  call void @each(ptr @add.13, i16 27, i16 65535)
  call void @each(ptr @add.14, i16 34, i16 65535)
  call void @each(ptr @add.15, i16 17, i16 65535)
  ret void
}
