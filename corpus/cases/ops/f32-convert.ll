; Written by corpus/ops.py --write. Each two bytes are the checksum of the results of one function. To find the
; operation that is wrong, run corpus/ops.py with its name.
; RUN: => 00 00 80 3e c6 d9 95 7c 89 31 e6 24 e0 9b e3 e8 26 ea 1f 6e 89 61 82 c8 9d 14 38 fa eb c4 00 00 00 00 04 5c 37 c6 96 3b
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
@side = internal addrspace(4) global i8 0
@in = internal addrspace(4) global [256 x i8] c"\F0\FF\7F\FF\00\00\00\80\00\00\00\00\00\00\00\00\06\00\00\00\00\00\00\00\00\00\FF\FF\FF\FF\FF\FF\6D\AA\43\F7\FF\FF\FF\FF\00\00\00\00\00\00\00\80\67\93\A3\67\38\08\00\00\FF\FF\FF\FF\FF\FF\FF\FF\22\02\00\00\00\00\00\00\8C\06\59\EE\7D\00\00\00\A0\00\00\00\00\00\00\00\00\00\00\00\00\00\00\00\01\00\00\00\8C\02\F3\D5\10\55\3B\42\7F\D2\A7\4B\0F\00\80\4E\14\9F\45\9D\C0\EE\E6\8E\84\4E\D9\6B\C9\D5\8E\50\99\BC\B4\6D\C6\57\81\58\1A\6F\06\C5\CC\2D\F7\4F\0D\E0\69\81\01\B9\89\DE\80\D6\50\BC\00\00\00\C5\CB\71\7E\F3\64\01\17\F5\5C\80\D7\16\06\00\00\80\3A\C1\C1\C0\58\F0\06\31\7C\CF\6E\E4\00\00\D4\BB\86\7F\DB\2A\23\50\1B\D6\45\B5\72\C1\4A\8D\75\D2\C7\0D\C7\D7\70\2C\E2\0E\78\1C\70\24\00\00\00\C7\8B\7A\79\A0\F6\02\C4\01\9D\06\6F\A6\00\00\80\FF\97\AF\49\08\EE\1A\49\7C\9A\1E\5F\DD"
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

; fptosi
define internal void @f32-convert.0(ptr addrspace(4) %in) noinline {
%a = load float, ptr addrspace(4) %in, align 1
%r.0 = fptosi float %a to i8
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
ret void
}

; fptosi
define internal void @f32-convert.1(ptr addrspace(4) %in) noinline {
%a = load float, ptr addrspace(4) %in, align 1
%r.0 = fptosi float %a to i16
store i16 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
ret void
}

; fptosi
define internal void @f32-convert.2(ptr addrspace(4) %in) noinline {
%a = load float, ptr addrspace(4) %in, align 1
%r.0 = fptosi float %a to i32
store i32 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
ret void
}

; fptosi
define internal void @f32-convert.3(ptr addrspace(4) %in) noinline {
%a = load float, ptr addrspace(4) %in, align 1
%r.0 = fptosi float %a to i64
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
ret void
}

; fptosi
define internal void @f32-convert.4(ptr addrspace(4) %in) noinline {
%a = load float, ptr addrspace(4) %in, align 1
%r.0 = fptosi float %a to i128
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
ret void
}

; fptosi.sat fptoui.sat
define internal void @f32-convert.5(ptr addrspace(4) %in) noinline {
%a = load float, ptr addrspace(4) %in, align 1
%r.0 = call i8 @llvm.fptosi.sat.i8.f32(float %a)
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i8 @llvm.fptoui.sat.i8.f32(float %a)
store i8 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
ret void
}

; fptosi.sat fptoui.sat
define internal void @f32-convert.6(ptr addrspace(4) %in) noinline {
%a = load float, ptr addrspace(4) %in, align 1
%r.0 = call i16 @llvm.fptosi.sat.i16.f32(float %a)
store i16 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i16 @llvm.fptoui.sat.i16.f32(float %a)
store i16 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 2), align 1
ret void
}

; fptosi.sat fptoui.sat
define internal void @f32-convert.7(ptr addrspace(4) %in) noinline {
%a = load float, ptr addrspace(4) %in, align 1
%r.0 = call i32 @llvm.fptosi.sat.i32.f32(float %a)
store i32 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i32 @llvm.fptoui.sat.i32.f32(float %a)
store i32 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
ret void
}

; fptosi.sat fptoui.sat
define internal void @f32-convert.8(ptr addrspace(4) %in) noinline {
%a = load float, ptr addrspace(4) %in, align 1
%r.0 = call i64 @llvm.fptosi.sat.i64.f32(float %a)
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i64 @llvm.fptoui.sat.i64.f32(float %a)
store i64 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
ret void
}

; fptosi.sat fptoui.sat
define internal void @f32-convert.9(ptr addrspace(4) %in) noinline {
%a = load float, ptr addrspace(4) %in, align 1
%r.0 = call i128 @llvm.fptosi.sat.i128.f32(float %a)
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call i128 @llvm.fptoui.sat.i128.f32(float %a)
store i128 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
ret void
}

; sitofp uitofp
define internal void @f32-convert.10(ptr addrspace(4) %in) noinline {
%a = load i8, ptr addrspace(4) %in, align 1
%r.0 = sitofp i8 %a to float
%nan.0 = fcmp uno float %r.0, %r.0
%s.0 = select i1 %nan.0, float bitcast (i32 2143289344 to float), float %r.0
store float %s.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = uitofp i8 %a to float
%nan.1 = fcmp uno float %r.1, %r.1
%s.1 = select i1 %nan.1, float bitcast (i32 2143289344 to float), float %r.1
store float %s.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
ret void
}

; sitofp uitofp
define internal void @f32-convert.11(ptr addrspace(4) %in) noinline {
%a = load i16, ptr addrspace(4) %in, align 1
%r.0 = sitofp i16 %a to float
%nan.0 = fcmp uno float %r.0, %r.0
%s.0 = select i1 %nan.0, float bitcast (i32 2143289344 to float), float %r.0
store float %s.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = uitofp i16 %a to float
%nan.1 = fcmp uno float %r.1, %r.1
%s.1 = select i1 %nan.1, float bitcast (i32 2143289344 to float), float %r.1
store float %s.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
ret void
}

; sitofp uitofp
define internal void @f32-convert.12(ptr addrspace(4) %in) noinline {
%a = load i32, ptr addrspace(4) %in, align 1
%r.0 = sitofp i32 %a to float
%nan.0 = fcmp uno float %r.0, %r.0
%s.0 = select i1 %nan.0, float bitcast (i32 2143289344 to float), float %r.0
store float %s.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = uitofp i32 %a to float
%nan.1 = fcmp uno float %r.1, %r.1
%s.1 = select i1 %nan.1, float bitcast (i32 2143289344 to float), float %r.1
store float %s.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
ret void
}

; sitofp uitofp
define internal void @f32-convert.13(ptr addrspace(4) %in) noinline {
%a = load i64, ptr addrspace(4) %in, align 1
%r.0 = sitofp i64 %a to float
%nan.0 = fcmp uno float %r.0, %r.0
%s.0 = select i1 %nan.0, float bitcast (i32 2143289344 to float), float %r.0
store float %s.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = uitofp i64 %a to float
%nan.1 = fcmp uno float %r.1, %r.1
%s.1 = select i1 %nan.1, float bitcast (i32 2143289344 to float), float %r.1
store float %s.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
ret void
}

; sitofp uitofp
define internal void @f32-convert.14(ptr addrspace(4) %in) noinline {
%a = load i128, ptr addrspace(4) %in, align 1
%r.0 = sitofp i128 %a to float
%nan.0 = fcmp uno float %r.0, %r.0
%s.0 = select i1 %nan.0, float bitcast (i32 2143289344 to float), float %r.0
store float %s.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = uitofp i128 %a to float
%nan.1 = fcmp uno float %r.1, %r.1
%s.1 = select i1 %nan.1, float bitcast (i32 2143289344 to float), float %r.1
store float %s.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
ret void
}

; fptoui
define internal void @f32-convert.15(ptr addrspace(4) %in) noinline {
%a = load float, ptr addrspace(4) %in, align 1
%r.0 = fptoui float %a to i8
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
ret void
}

; fptoui
define internal void @f32-convert.16(ptr addrspace(4) %in) noinline {
%a = load float, ptr addrspace(4) %in, align 1
%r.0 = fptoui float %a to i16
store i16 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
ret void
}

; fptoui
define internal void @f32-convert.17(ptr addrspace(4) %in) noinline {
%a = load float, ptr addrspace(4) %in, align 1
%r.0 = fptoui float %a to i32
store i32 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
ret void
}

; fptoui
define internal void @f32-convert.18(ptr addrspace(4) %in) noinline {
%a = load float, ptr addrspace(4) %in, align 1
%r.0 = fptoui float %a to i64
store i64 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
ret void
}

; fptoui
define internal void @f32-convert.19(ptr addrspace(4) %in) noinline {
%a = load float, ptr addrspace(4) %in, align 1
%r.0 = fptoui float %a to i128
store i128 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
ret void
}

define void @run_tests() {
  store i16 0, ptr addrspace(4) @pos
  call void @each(ptr @f32-convert.0, i16 1, i16 6258)
  call void @each(ptr @f32-convert.1, i16 2, i16 23666)
  call void @each(ptr @f32-convert.2, i16 4, i16 23794)
  call void @each(ptr @f32-convert.3, i16 8, i16 32754)
  call void @each(ptr @f32-convert.4, i16 16, i16 32766)
  call void @each(ptr @f32-convert.5, i16 2, i16 65535)
  call void @each(ptr @f32-convert.6, i16 4, i16 65535)
  call void @each(ptr @f32-convert.7, i16 8, i16 65535)
  call void @each(ptr @f32-convert.8, i16 16, i16 65535)
  call void @each(ptr @f32-convert.9, i16 32, i16 65535)
  call void @each(ptr @f32-convert.10, i16 8, i16 65535)
  call void @each(ptr @f32-convert.11, i16 8, i16 65535)
  call void @each(ptr @f32-convert.12, i16 8, i16 65535)
  call void @each(ptr @f32-convert.13, i16 8, i16 65535)
  call void @each(ptr @f32-convert.14, i16 8, i16 65535)
  call void @each(ptr @f32-convert.15, i16 1, i16 6258)
  call void @each(ptr @f32-convert.16, i16 2, i16 6258)
  call void @each(ptr @f32-convert.17, i16 4, i16 6386)
  call void @each(ptr @f32-convert.18, i16 8, i16 7154)
  call void @each(ptr @f32-convert.19, i16 16, i16 7162)
  ret void
}
