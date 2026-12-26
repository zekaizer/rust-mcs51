; external.ll for the interpreter of LLVM (llubi): the kind of end becomes the exit code, the line is printed.
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
@format = private constant [4 x i8] c"%d\0A\00"
@character = private constant [3 x i8] c"%c\00"
declare void @exit(i16) noreturn
declare i16 @printf(ptr, ...)
define void @__external_assert(i16 %line) noreturn { call void @stop(i16 65, i16 %line) unreachable }
define void @__external_panic() noreturn { call void @stop(i16 80, i16 0) unreachable }
define void @__external_exit(i16 %code) noreturn { call void @stop(i16 88, i16 %code) unreachable }
define internal void @stop(i16 %kind, i16 %line) noreturn {
  %n = call i16 (ptr, ...) @printf(ptr @format, i16 %line)
  call void @exit(i16 %kind)
  unreachable
}
define void @__external_putc(i16 %c) {
  %n = call i16 (ptr, ...) @printf(ptr @character, i16 %c)
  ret void
}

; For Rust, which calls it to compare arrays. A C test has the one of libc.c.
define weak i16 @memcmp(ptr %a, ptr %b, i16 %size) {
  br label %loop
loop:
  %k = phi i16 [ 0, %0 ], [ %next, %same ]
  %end = icmp eq i16 %k, %size
  br i1 %end, label %equal, label %compare
compare:
  %p = getelementptr i8, ptr %a, i16 %k
  %q = getelementptr i8, ptr %b, i16 %k
  %x = load i8, ptr %p
  %y = load i8, ptr %q
  %next = add i16 %k, 1
  %differ = icmp ne i8 %x, %y
  br i1 %differ, label %different, label %same
same:
  br label %loop
different:
  %less = icmp ult i8 %x, %y
  %r = select i1 %less, i16 -1, i16 1
  ret i16 %r
equal:
  ret i16 0
}
