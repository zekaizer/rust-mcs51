; Written by corpus/ops.py --write. Each two bytes are the checksum of the results of one function. To find the
; operation that is wrong, run corpus/ops.py with its name.
; RUN: => 4e 90
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
@side = internal addrspace(4) global i8 0
@in = internal addrspace(4) global [512 x i8] c"\00\00\80\5F\8F\92\2A\F2\BD\5C\FB\4C\17\25\95\3C\0F\00\00\3E\18\FA\7E\B9\C0\CF\E1\5E\4C\24\82\D7\C9\FA\6E\43\92\3D\74\26\35\5E\FC\40\D9\C3\DD\DD\2D\36\99\50\0A\91\EA\00\7F\0F\16\30\75\E0\7C\BC\D4\95\63\39\C0\95\B9\CA\D5\39\10\CF\2F\A6\5D\0A\01\82\AC\41\82\1B\53\C0\CB\F8\DC\6B\94\03\48\06\7E\F5\01\00\A6\0B\48\5B\EE\3B\1D\0E\E5\BB\F5\16\00\00\00\BF\82\94\AF\50\A3\08\FC\C6\37\5D\82\84\0B\00\00\C8\5D\26\09\B6\45\1F\4D\71\11\F5\7D\83\00\00\08\D3\F1\2E\61\B9\D7\95\70\8C\13\9F\55\81\88\61\09\54\78\60\59\D5\72\AE\32\44\2D\6A\EB\0D\00\00\80\BF\CE\CF\97\85\55\7B\8D\D7\46\05\4A\9A\CF\C9\41\CA\7F\F4\D8\D0\C4\5E\0F\FB\C1\A6\3F\C5\01\00\80\7F\3B\AD\36\B5\D2\56\1C\2C\65\93\30\23\00\00\F0\B8\65\CC\7B\EE\58\4D\A5\C2\45\11\6C\87\CE\01\80\47\B7\E9\11\47\9B\C7\18\02\B0\6A\EA\73\DD\A3\B8\52\3A\3F\FD\64\AA\1F\66\2F\E5\4D\72\EB\44\71\16\C2\DE\8E\4B\03\2A\C1\DC\FF\61\D0\86\B5\A7\6E\2F\00\BB\BF\48\80\A6\35\23\8F\40\72\C9\7D\00\00\00\00\D3\30\60\D9\97\B1\FE\AE\4C\C5\DC\02\6F\C2\4F\00\48\F6\45\5F\60\FC\0F\E1\0B\7E\08\24\27\1F\DD\BE\9B\CB\C9\79\AD\19\18\E9\11\BF\F9\BF\CC\01\00\80\4E\0D\E2\24\A5\EF\2E\F4\B2\DA\BE\07\D4\92\4D\42\5E\CD\10\8B\BB\A1\68\2B\D9\2E\21\DF\1A\00\00\80\97\A9\BF\DA\28\14\83\A1\8E\84\49\4D\00\00\94\3A\13\46\3D\86\75\8D\EE\63\B5\E0\1E\20\00\00\C0\54\2E\55\65\43\01\52\A5\3D\69\65\FD\94\00\00\80\5F\EC\03\39\4F\1F\B5\74\05\F6\92\5D\7F\B9\62\04\80\3E\ED\B5\63\08\5C\CD\34\50\3B\31\96\00\00\80\7F\70\6B\82\0F\CF\58\A2\C4\3E\DE\3D\56\00\00\78\3E\D5\4D\62\2F\82\7D\32\62\3C\A5\65\87\0E\30\08\CB\24\73\3F\0A\36\69\BA\B6\9B\E5\69\FE"
@tmp = internal addrspace(4) global [18 x i8] zeroinitializer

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

; fcmp.oeq fcmp.ueq fcmp.one fcmp.une fcmp.olt fcmp.ult fcmp.ole fcmp.ule fcmp.ogt fcmp.ugt fcmp.oge fcmp.uge fcmp.ord fcmp.uno fselect
define internal void @f32-compare.0(ptr addrspace(4) %in) noinline {
%a = load float, ptr addrspace(4) %in, align 1
%p1 = getelementptr i8, ptr addrspace(4) %in, i16 16
%b = load float, ptr addrspace(4) %p1, align 1
%c1.0 = fcmp oeq float %a, %b
%r.0 = zext i1 %c1.0 to i8
store i8 %r.0, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 0), align 1
%c1.1 = fcmp ueq float %a, %b
%r.1 = zext i1 %c1.1 to i8
store i8 %r.1, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 1), align 1
%c1.2 = fcmp one float %a, %b
%r.2 = zext i1 %c1.2 to i8
store i8 %r.2, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 2), align 1
%c1.3 = fcmp une float %a, %b
%r.3 = zext i1 %c1.3 to i8
store i8 %r.3, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 3), align 1
%c1.4 = fcmp olt float %a, %b
%r.4 = zext i1 %c1.4 to i8
store i8 %r.4, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 4), align 1
%c1.5 = fcmp ult float %a, %b
%r.5 = zext i1 %c1.5 to i8
store i8 %r.5, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 5), align 1
%c1.6 = fcmp ole float %a, %b
%r.6 = zext i1 %c1.6 to i8
store i8 %r.6, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 6), align 1
%c1.7 = fcmp ule float %a, %b
%r.7 = zext i1 %c1.7 to i8
store i8 %r.7, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 7), align 1
%c1.8 = fcmp ogt float %a, %b
%r.8 = zext i1 %c1.8 to i8
store i8 %r.8, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 8), align 1
%c1.9 = fcmp ugt float %a, %b
%r.9 = zext i1 %c1.9 to i8
store i8 %r.9, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 9), align 1
%c1.10 = fcmp oge float %a, %b
%r.10 = zext i1 %c1.10 to i8
store i8 %r.10, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 10), align 1
%c1.11 = fcmp uge float %a, %b
%r.11 = zext i1 %c1.11 to i8
store i8 %r.11, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 11), align 1
%c1.12 = fcmp ord float %a, %b
%r.12 = zext i1 %c1.12 to i8
store i8 %r.12, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 12), align 1
%c1.13 = fcmp uno float %a, %b
%r.13 = zext i1 %c1.13 to i8
store i8 %r.13, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 13), align 1
%c1.14 = fcmp olt float %a, %b
%r.14 = select i1 %c1.14, float %a, float %b
%nan.14 = fcmp uno float %r.14, %r.14
%s.14 = select i1 %nan.14, float bitcast (i32 2143289344 to float), float %r.14
store float %s.14, ptr addrspace(4) getelementptr (i8, ptr addrspace(4) @tmp, i16 14), align 1
ret void
}

define void @run_tests() {
  store i16 0, ptr addrspace(4) @pos
  call void @each(ptr @f32-compare.0, i16 18, i16 65535)
  ret void
}
