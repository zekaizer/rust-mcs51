; RUN: => 01
; The logarithms of the powers of ten. The counter of the outer loop is a pair of registers with a part that has only its low
; byte. That part and the others share a place on the stack, and the whole pair is loaded from there for the next round.
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"

define void @run_tests() {
  call void @powers()
  store volatile i8 1, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4))
  ret void
}

define void @powers() #0 {
  %1 = tail call fastcc noundef i32 @log10(i64 noundef -1) #6
  %2 = icmp eq i32 %1, 19
  br label %outer

outer:
  %3 = phi i32 [ %6, %next ], [ 0, %0 ]
  %4 = icmp samesign ugt i32 %3, 3
  br i1 %4, label %57, label %5

5:
  %6 = add nuw nsw i32 %3, 1
  %7 = icmp eq i32 %3, 0
  br i1 %7, label %check, label %inner

inner:
  %8 = phi i64 [ %17, %16 ], [ 1, %5 ]
  %9 = phi i32 [ %18, %16 ], [ %3, %5 ]
  %10 = phi i64 [ %19, %16 ], [ 10, %5 ]
  %11 = and i32 %9, 1
  %12 = icmp eq i32 %11, 0
  br i1 %12, label %16, label %13

13:
  %14 = mul i64 %8, %10
  %15 = icmp eq i32 %9, 1
  br i1 %15, label %power, label %16

16:
  %17 = phi i64 [ %14, %13 ], [ %8, %inner ]
  %18 = lshr i32 %9, 1
  %19 = mul i64 %10, %10
  br label %inner

power:
  %20 = icmp ugt i64 %14, 9
  %21 = add i64 %14, -9
  %22 = tail call fastcc noundef i32 @log10(i64 noundef %21) #6
  %23 = add nsw i32 %3, -1
  %24 = icmp eq i32 %22, %23
  %25 = add i64 %14, -1
  %26 = tail call fastcc noundef i32 @log10(i64 noundef %25) #6
  %27 = icmp eq i32 %26, %22
  br label %check

check:
  %28 = phi i1 [ false, %5 ], [ true, %power ]
  %29 = phi i64 [ 1, %5 ], [ %14, %power ]
  %30 = tail call fastcc noundef i32 @log10(i64 noundef %29) #6
  %31 = icmp eq i32 %30, %3
  br i1 %31, label %33, label %32

32:
  tail call fastcc void @wrong() #7
  unreachable

33:
  %34 = add i64 %29, 1
  %35 = tail call fastcc noundef i32 @log10(i64 noundef %34) #6
  %36 = icmp eq i32 %35, %3
  br i1 %36, label %38, label %37

37:
  tail call fastcc void @wrong() #7
  unreachable

38:
  br i1 %28, label %39, label %next

39:
  %40 = add i64 %29, 9
  %41 = tail call fastcc noundef i32 @log10(i64 noundef %40) #6
  %42 = icmp eq i32 %41, %3
  %43 = add i64 %29, -9
  %44 = tail call fastcc noundef i32 @log(i64 noundef %43) #6
  %45 = add nsw i32 %3, -1
  %46 = icmp eq i32 %44, %45
  %47 = add i64 %29, -1
  %48 = tail call fastcc noundef i32 @log(i64 noundef %47) #6
  %49 = icmp eq i32 %48, %45
  br label %next

next:
  %50 = tail call fastcc noundef i32 @log(i64 noundef %29) #6
  %51 = icmp eq i32 %50, %3
  %52 = tail call fastcc noundef i32 @log(i64 noundef %34) #6
  %53 = icmp eq i32 %52, %3
  %54 = add i64 %29, 9
  %55 = tail call fastcc noundef i32 @log(i64 noundef %54) #6
  %56 = icmp eq i32 %55, %3
  br label %outer

57:
  ret void
}

define internal fastcc noundef i32 @log10(i64 noundef %0) #1 {
  %2 = alloca [5 x i8], align 1
  call void @llvm.lifetime.start.p0(ptr nonnull %2)
  call fastcc void @digits(ptr noalias nofree noundef align 1 captures(none) dereferenceable(5) %2, i64 noundef %0) #6
  %3 = load i8, ptr %2, align 1
  %4 = trunc nuw i8 %3 to i1
  %5 = getelementptr inbounds nuw i8, ptr %2, i16 1
  %6 = load i32, ptr %5, align 1
  call void @llvm.lifetime.end.p0(ptr nonnull %2)
  ret i32 %6
}

declare void @llvm.lifetime.start.p0(ptr captures(none)) #2

declare void @llvm.lifetime.end.p0(ptr captures(none)) #2

define fastcc noundef i32 @log(i64 noundef %0) #1 {
  %2 = alloca [5 x i8], align 1
  call void @llvm.lifetime.start.p0(ptr nonnull %2)
  call fastcc void @digits(ptr noalias nofree noundef nonnull align 1 captures(none) dereferenceable(5) %2, i64 noundef %0) #6
  %3 = load i8, ptr %2, align 1
  %4 = trunc nuw i8 %3 to i1
  %5 = getelementptr inbounds nuw i8, ptr %2, i16 1
  %6 = load i32, ptr %5, align 1
  call void @llvm.lifetime.end.p0(ptr nonnull %2)
  ret i32 %6
}

define internal fastcc void @digits(ptr dead_on_unwind noalias nofree noundef nonnull writable writeonly align 1 captures(none) dereferenceable(5) initializes((0, 1)) %0, i64 noundef %1) #3 {
  %3 = icmp eq i64 %1, 0
  %4 = icmp ugt i64 %1, 9999999999
  %5 = udiv i64 %1, 10000000000
  %6 = select i1 %4, i32 10, i32 0
  %7 = select i1 %4, i64 %5, i64 %1
  %8 = icmp samesign ugt i64 %7, 99999
  %9 = trunc nuw nsw i64 %7 to i32
  br i1 %8, label %10, label %small

10:
  %11 = udiv i64 %7, 100000
  %12 = or disjoint i32 %6, 5
  %13 = trunc nuw nsw i64 %11 to i32
  br label %small

small:
  %14 = phi i32 [ %12, %10 ], [ %6, %2 ]
  %15 = phi i32 [ %13, %10 ], [ %9, %2 ]
  %16 = add nuw nsw i32 %15, 393206
  %17 = add nuw nsw i32 %15, 524188
  %18 = and i32 %16, %17
  %19 = add nuw nsw i32 %15, 916504
  %20 = add nuw nsw i32 %15, 514288
  %21 = and i32 %19, %20
  %22 = xor i32 %18, %21
  %23 = lshr i32 %22, 17
  %24 = add nuw nsw i32 %23, %14
  %25 = getelementptr inbounds nuw i8, ptr %0, i16 1
  store i32 %24, ptr %25, align 1
  store i8 1, ptr %0, align 1
  ret void
}

define fastcc void @wrong() #4 {
entry:
  store volatile i8 -1, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4))
  br label %stop

stop:
  br label %stop
}

; uselistorder directives
uselistorder ptr @log10, { 5, 4, 3, 2, 1, 0 }
uselistorder ptr @log, { 4, 3, 2, 1, 0 }
uselistorder ptr @digits, { 1, 0 }
uselistorder ptr @wrong, { 1, 0 }

attributes #0 = { minsize nounwind optsize }
attributes #1 = { inlinehint minsize nounwind optsize }
attributes #2 = { nocallback nofree nosync nounwind willreturn memory(argmem: readwrite) }
attributes #3 = { inlinehint minsize mustprogress nofree norecurse nosync nounwind optsize willreturn memory(argmem: write) }
attributes #4 = { cold minsize noinline noreturn nounwind optsize }
attributes #6 = { nounwind }
attributes #7 = { noreturn nounwind }
