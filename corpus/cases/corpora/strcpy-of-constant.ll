; XFAIL: => 61 62 63 64 65 66 00
; Wrong code. A C library in the same module, called with a constant: the memory model makes strcpy read CODE. InstCombine
; runs later, still knows the function by its name and replaces the call by a memcpy between its plain pointers: with
; -mcs51-ram=xdata the constant is read from XDATA, with idata the program does not link.
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
@s = private constant [7 x i8] c"abcdef\00"
@a = internal global [7 x i8] zeroinitializer
define internal ptr @strcpy(ptr %to, ptr %from) noinline {
  br label %loop
loop:
  %k = phi i16 [ 0, %0 ], [ %n, %loop ]
  %p = getelementptr i8, ptr %from, i16 %k
  %q = getelementptr i8, ptr %to, i16 %k
  %v = load i8, ptr %p
  store i8 %v, ptr %q
  %n = add i16 %k, 1
  %c = icmp eq i8 %v, 0
  br i1 %c, label %end, label %loop
end:
  ret ptr %to
}
define void @run_tests() {
  call ptr @strcpy(ptr @a, ptr @s)
  %v = load volatile i56, ptr @a, align 1
  store volatile i56 %v, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4)), align 1
  ret void
}
