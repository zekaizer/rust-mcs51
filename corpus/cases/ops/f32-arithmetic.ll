; Written by corpus/ops.py --write. Each two bytes are the checksum of the results of one function. To find the
; operation that is wrong, run corpus/ops.py with its name.
; RUN: => ea 4c
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
@side = internal addrspace(4) global i8 0
@in = internal addrspace(4) global [768 x i8] c"\00\00\C0\D1\F6\4A\39\5E\C3\CD\3F\E3\E1\95\26\22\10\00\00\3B\CF\EA\25\84\D7\C9\9C\C4\AC\E6\61\8C\00\00\E4\49\AE\BF\93\A7\1B\6A\DB\4A\52\05\17\B7\D0\93\13\B9\63\7B\F4\3A\5A\28\F2\C1\96\D9\AA\66\33\54\DB\EE\AA\C6\1B\56\A5\79\60\B2\69\76\E9\9F\16\00\00\00\CE\31\49\E2\34\8C\ED\9B\CF\F5\9A\13\7D\BD\1D\54\B1\FD\6B\33\01\A1\4B\69\7E\BA\79\1A\00\00\5C\BD\BB\05\48\86\AC\CE\67\2F\1D\B9\E9\79\00\00\80\43\4A\43\79\9C\05\6B\E8\EB\0E\0B\63\0A\00\00\7F\C3\4E\5F\D5\80\9B\69\C4\C1\52\C5\95\21\FF\FF\7F\CB\1A\6C\BC\63\90\67\0D\19\5D\E7\5C\25\FF\FF\7F\CB\9B\94\76\07\A5\3D\23\C2\0A\6A\03\DD\00\00\00\CD\FF\C4\65\88\47\E7\BB\82\8F\3B\C6\07\0C\00\00\43\A0\8C\15\38\64\73\32\29\78\1C\BC\86\02\00\00\00\9E\85\E4\E0\EB\07\D2\C1\96\75\72\92\45\A4\8C\BE\A8\9D\06\38\DA\82\E2\39\AF\B9\7C\B5\2A\4D\46\CC\76\ED\04\01\E0\06\37\E1\09\89\D3\72\EC\B4\6E\C2\0C\5B\88\A1\35\4C\05\A8\4E\23\22\72\00\00\20\42\9D\EF\EE\F9\40\4A\0A\80\09\D9\06\13\14\00\00\3E\9D\C4\AD\B1\12\12\04\65\C0\9D\8D\F9\00\00\80\CF\FA\05\0E\41\B2\AC\25\16\5C\97\48\49\00\00\90\49\02\F9\CC\FB\53\6E\E7\82\4D\3C\72\38\FF\FF\FF\CE\3D\C2\09\49\E7\F9\7A\66\9B\85\2A\07\92\62\35\B7\B6\0A\4F\65\99\5B\9B\5D\10\F6\08\AF\FF\FF\7F\80\8A\9C\83\B2\E6\A4\3A\BB\82\13\6E\30\1A\00\00\D4\2A\4D\03\B7\19\C8\6B\67\41\0C\66\1F\00\00\80\41\B8\EE\A3\09\BE\4A\97\C5\5D\88\C4\0F\00\00\60\4C\B0\84\AF\4A\F6\5C\9C\CD\AE\81\BD\E1\00\00\00\5F\45\BB\97\1E\FA\48\02\50\C5\43\53\E8\00\00\3C\C1\07\DC\90\87\21\3F\63\E4\04\4F\1A\A3\08\00\80\CD\C5\4E\15\6A\B8\95\C8\39\E4\BF\C6\F9\55\12\8E\42\50\99\5F\93\C5\6B\9E\6A\05\8B\FA\F6\00\00\FE\42\61\13\72\2D\E0\0B\0C\96\66\E4\75\0C\1C\00\00\C6\D2\2E\83\4B\9D\AB\4C\E6\28\3A\FA\90\14\49\E7\3C\3C\4E\41\2F\EC\7E\43\0C\2C\64\EE\07\00\FE\FF\C6\A9\CC\C5\B2\2E\13\7D\FD\FB\63\A0\75\C7\6B\11\43\88\9D\E5\91\22\6D\84\2C\19\D2\25\F8\01\00\00\CB\7A\92\BD\1B\60\85\BC\3D\5E\66\CA\5B\4C\A9\C1\C8\C2\42\FB\58\5C\9B\56\73\3C\ED\4E\95\00\00\00\C0\C0\7E\B3\3E\F9\1E\2D\43\08\4A\05\BC\00\00\20\BF\36\C2\35\44\11\6C\22\7D\F7\0C\B0\31\DD\54\0E\BB\1F\4E\F5\B0\55\29\E3\04\58\8F\D4\3D\1F\7B\B9\E9\4B\69\A5\6F\CD\01\4F\22\1F\A2\43\D7\01\00\00\3F\49\D8\B7\DC\D1\4A\2B\AF\D3\8C\91\37\58\A4\89\BF\93\AF\1F\19\DF\5E\41\D9\28\6A\FE\6B\02\00\00\00\12\06\A1\72\09\3B\D7\84\26\2D\1F\D4\00\00\B0\D4\B3\41\B6\23\EE\78\31\E3\38\C7\9D\BA\05\00\00\80\31\00\3D\25\59\E7\A4\36\E7\4A\23\A3"
@tmp = internal addrspace(4) global [44 x i8] zeroinitializer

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

; fadd fsub fmul fdiv frem fma fmuladd sqrt fneg fabs copysign
define internal void @f32-arithmetic.0(ptr addrspace(4) %in) noinline {
%a = load float, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load float, ptr addrspace(4) %p1, align 1
%p2 = getelementptr i8, ptr addrspace(4) %in, i16 32
%c = load float, ptr addrspace(4) %p2, align 1
%r.0 = fadd float %a, %b
%nan.0 = fcmp uno float %r.0, %r.0
%s.0 = select i1 %nan.0, float bitcast (i32 2143289344 to float), float %r.0
store float %s.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = fsub float %a, %b
%nan.1 = fcmp uno float %r.1, %r.1
%s.1 = select i1 %nan.1, float bitcast (i32 2143289344 to float), float %r.1
store float %s.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
%r.2 = fmul float %a, %b
%nan.2 = fcmp uno float %r.2, %r.2
%s.2 = select i1 %nan.2, float bitcast (i32 2143289344 to float), float %r.2
store float %s.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.3 = fdiv float %a, %b
%nan.3 = fcmp uno float %r.3, %r.3
%s.3 = select i1 %nan.3, float bitcast (i32 2143289344 to float), float %r.3
store float %s.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 12), align 1
%r.4 = frem float %a, %b
%nan.4 = fcmp uno float %r.4, %r.4
%s.4 = select i1 %nan.4, float bitcast (i32 2143289344 to float), float %r.4
store float %s.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%r.5 = call float @llvm.fma.f32(float %a, float %b, float %c)
%nan.5 = fcmp uno float %r.5, %r.5
%s.5 = select i1 %nan.5, float bitcast (i32 2143289344 to float), float %r.5
store float %s.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 20), align 1
%r.6 = call float @llvm.fmuladd.f32(float %a, float %b, float %c)
%nan.6 = fcmp uno float %r.6, %r.6
%s.6 = select i1 %nan.6, float bitcast (i32 2143289344 to float), float %r.6
store float %s.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
%r.7 = call float @llvm.sqrt.f32(float %a)
%nan.7 = fcmp uno float %r.7, %r.7
%s.7 = select i1 %nan.7, float bitcast (i32 2143289344 to float), float %r.7
store float %s.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 28), align 1
%r.8 = fneg float %a
%nan.8 = fcmp uno float %r.8, %r.8
%s.8 = select i1 %nan.8, float bitcast (i32 2143289344 to float), float %r.8
store float %s.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 32), align 1
%r.9 = call float @llvm.fabs.f32(float %a)
%nan.9 = fcmp uno float %r.9, %r.9
%s.9 = select i1 %nan.9, float bitcast (i32 2143289344 to float), float %r.9
store float %s.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 36), align 1
%r.10 = call float @llvm.copysign.f32(float %a, float %b)
%nan.10 = fcmp uno float %r.10, %r.10
%s.10 = select i1 %nan.10, float bitcast (i32 2143289344 to float), float %r.10
store float %s.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 40), align 1
ret void
}

define void @run_tests() {
  store i16 0, ptr addrspace(4) @pos
  call void @each(ptr @f32-arithmetic.0, i16 44, i16 65535)
  ret void
}
