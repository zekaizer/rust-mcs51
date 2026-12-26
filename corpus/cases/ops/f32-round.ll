; Written by corpus/ops.py --write. Each two bytes are the checksum of the results of one function. To find the
; operation that is wrong, run corpus/ops.py with its name.
; RUN: => 65 f5
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
@side = internal addrspace(4) global i8 0
@in = internal addrspace(4) global [512 x i8] c"\00\00\20\C0\1C\BA\58\A5\E6\5A\D4\64\92\B3\E8\EF\00\00\80\C7\91\66\64\57\E7\5A\ED\09\80\78\EB\32\00\00\74\42\68\A0\60\1B\27\44\F2\AB\2E\60\11\CB\38\6D\40\50\39\53\E1\D3\65\C9\99\92\8D\7C\4B\2C\0C\00\80\B7\72\70\5C\7D\31\F5\26\5B\B6\93\6E\68\B3\91\20\1A\4B\10\19\A4\F6\A0\39\BF\2A\B8\26\76\1F\00\80\C0\B1\0B\BA\07\64\51\6C\E3\BE\4D\B2\65\68\B5\49\C5\B8\E6\9E\BD\40\9C\F6\5D\93\F1\E1\42\36\25\5A\C9\89\FB\A7\AF\F0\2B\0B\07\95\5B\AA\7A\00\00\C0\7F\58\33\F2\9C\EF\B6\D3\97\45\2C\AA\AB\FF\FF\7F\DF\A9\6B\C6\72\C5\B0\C9\B6\66\7F\DB\06\FF\FF\FF\DE\7C\A8\0D\EE\6F\37\1C\B2\0A\EA\C8\EE\00\00\00\5F\2C\3D\05\CE\15\B5\75\B2\A3\A6\F0\62\00\00\00\C3\B3\F7\E8\01\68\64\54\FC\6A\DF\74\5B\6F\23\DE\BD\79\12\93\A3\75\2E\D8\9D\A6\75\84\BD\00\00\3C\44\77\42\66\3A\6E\7C\F7\EA\74\0F\19\B8\2B\00\00\80\CC\55\47\9E\AC\5C\41\D2\6C\53\5E\A7\0B\00\80\B7\28\A0\9B\AB\C5\1D\CC\38\43\F1\DF\89\21\48\A1\BB\E1\17\D1\B4\B3\70\D3\33\C5\49\AD\AC\23\01\00\80\4B\06\8A\A1\15\D7\E5\43\D5\CC\62\B5\00\00\3C\BD\00\BE\6B\B6\0B\C6\C5\63\FA\51\FF\ED\D6\40\17\CF\76\46\A7\E7\6B\58\42\8F\08\58\C9\EE\4D\E9\27\43\93\56\AD\21\B3\33\06\85\DE\AE\E7\DD\00\00\38\C5\82\09\4E\3D\40\16\CF\B6\62\00\55\AF\70\25\00\00\00\25\4D\ED\5E\70\36\D6\89\F9\B9\BC\C8\30\5C\AE\58\DC\8C\9D\11\E6\6F\D8\27\42\AD\50\FF\FF\FF\BE\D0\5F\22\17\9E\F2\7F\3B\45\CE\94\80\6A\07\00\80\69\25\35\19\8D\AE\43\4B\E0\AC\2F\E9\70\AE\4A\B5\54\79\F0\C8\0F\EE\8F\4C\E7\8B\6D\04\00\00\A0\B7\1C\61\18\C9\31\41\F5\10\54\1B\4E\E5\00\00\DC\CF\7B\C6\34\B8\DB\FC\EF\0D\B2\8E\13\75\00\00\60\50\25\D5\00\66\36\20\70\38\3A\99\3B\AE"
@tmp = internal addrspace(4) global [52 x i8] zeroinitializer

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

; trunc floor ceil round roundeven rint nearbyint minnum maxnum minimumnum maximumnum minimum maximum
define internal void @f32-round.0(ptr addrspace(4) %in) noinline {
%a = load float, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load float, ptr addrspace(4) %p1, align 1
%r.0 = call float @llvm.trunc.f32(float %a)
%nan.0 = fcmp uno float %r.0, %r.0
%s.0 = select i1 %nan.0, float bitcast (i32 2143289344 to float), float %r.0
store float %s.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%r.1 = call float @llvm.floor.f32(float %a)
%nan.1 = fcmp uno float %r.1, %r.1
%s.1 = select i1 %nan.1, float bitcast (i32 2143289344 to float), float %r.1
store float %s.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
%r.2 = call float @llvm.ceil.f32(float %a)
%nan.2 = fcmp uno float %r.2, %r.2
%s.2 = select i1 %nan.2, float bitcast (i32 2143289344 to float), float %r.2
store float %s.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%r.3 = call float @llvm.round.f32(float %a)
%nan.3 = fcmp uno float %r.3, %r.3
%s.3 = select i1 %nan.3, float bitcast (i32 2143289344 to float), float %r.3
store float %s.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 12), align 1
%r.4 = call float @llvm.roundeven.f32(float %a)
%nan.4 = fcmp uno float %r.4, %r.4
%s.4 = select i1 %nan.4, float bitcast (i32 2143289344 to float), float %r.4
store float %s.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 16), align 1
%r.5 = call float @llvm.rint.f32(float %a)
%nan.5 = fcmp uno float %r.5, %r.5
%s.5 = select i1 %nan.5, float bitcast (i32 2143289344 to float), float %r.5
store float %s.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 20), align 1
%r.6 = call float @llvm.nearbyint.f32(float %a)
%nan.6 = fcmp uno float %r.6, %r.6
%s.6 = select i1 %nan.6, float bitcast (i32 2143289344 to float), float %r.6
store float %s.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 24), align 1
%r.7 = call float @llvm.minnum.f32(float %a, float %b)
%nan.7 = fcmp uno float %r.7, %r.7
%s.7 = select i1 %nan.7, float bitcast (i32 2143289344 to float), float %r.7
store float %s.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 28), align 1
%r.8 = call float @llvm.maxnum.f32(float %a, float %b)
%nan.8 = fcmp uno float %r.8, %r.8
%s.8 = select i1 %nan.8, float bitcast (i32 2143289344 to float), float %r.8
store float %s.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 32), align 1
%r.9 = call float @llvm.minimumnum.f32(float %a, float %b)
%nan.9 = fcmp uno float %r.9, %r.9
%s.9 = select i1 %nan.9, float bitcast (i32 2143289344 to float), float %r.9
store float %s.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 36), align 1
%r.10 = call float @llvm.maximumnum.f32(float %a, float %b)
%nan.10 = fcmp uno float %r.10, %r.10
%s.10 = select i1 %nan.10, float bitcast (i32 2143289344 to float), float %r.10
store float %s.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 40), align 1
%r.11 = call float @llvm.minimum.f32(float %a, float %b)
%nan.11 = fcmp uno float %r.11, %r.11
%s.11 = select i1 %nan.11, float bitcast (i32 2143289344 to float), float %r.11
store float %s.11, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 44), align 1
%r.12 = call float @llvm.maximum.f32(float %a, float %b)
%nan.12 = fcmp uno float %r.12, %r.12
%s.12 = select i1 %nan.12, float bitcast (i32 2143289344 to float), float %r.12
store float %s.12, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 48), align 1
ret void
}

define void @run_tests() {
  store i16 0, ptr addrspace(4) @pos
  call void @each(ptr @f32-round.0, i16 52, i16 65535)
  ret void
}
