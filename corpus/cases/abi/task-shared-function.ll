; Two tasks, each with its own stack, take turns inside the same function. Its locals must survive the turn of the other
; task (R4), wherever the memory model puts them.
; Expected: what @work returns without a second task, 5 * seed + 10 for the seeds 1, 3, 5 and 2, 4, 6.
; RUN: => 0f 19 23 14 1e 28
target triple = "mcs51"

module asm ".section .text.__switch,\22ax\22"
module asm "__switch:"
module asm "  mov a, other"
module asm "  mov other, 0x81"
module asm "  mov 0x81, a"
module asm "  ret"

@other = addrspace(1) global i8 0                 ; stack pointer of the task that waits
@stack = internal addrspace(2) global [64 x i8] zeroinitializer
@results = internal global [6 x i8] zeroinitializer
@name = internal constant ptr @task, section ".mcs51.task.task"
@llvm.used = appending global [1 x ptr] [ptr @name], section "llvm.metadata"

define internal i8 @work(i8 %seed) noinline nounwind {
  %t = alloca [5 x i8]
  %v0 = add i8 %seed, 0
  %p0 = getelementptr i8, ptr %t, i16 0
  store volatile i8 %v0, ptr %p0
  %v1 = add i8 %seed, 1
  %p1 = getelementptr i8, ptr %t, i16 1
  store volatile i8 %v1, ptr %p1
  %v2 = add i8 %seed, 2
  %p2 = getelementptr i8, ptr %t, i16 2
  store volatile i8 %v2, ptr %p2
  %v3 = add i8 %seed, 3
  %p3 = getelementptr i8, ptr %t, i16 3
  store volatile i8 %v3, ptr %p3
  %v4 = add i8 %seed, 4
  %p4 = getelementptr i8, ptr %t, i16 4
  store volatile i8 %v4, ptr %p4
  call void asm sideeffect "lcall __switch", "~{a},~{b},~{psw},~{dptr},~{r0},~{r1},~{r2},~{r3},~{r4},~{r5},~{r6},~{r7},~{im0},~{im1},~{im2},~{im3},~{im4},~{im5},~{im6},~{im7},~{im8},~{im9},~{im10},~{im11},~{im12},~{im13},~{im14},~{im15},~{im16},~{im17},~{im18},~{im19},~{im20},~{im21},~{im22},~{im23},~{memory}"() "mcs51-task-switch"
  %b0 = load volatile i8, ptr %p0
  %b1 = load volatile i8, ptr %p1
  %b2 = load volatile i8, ptr %p2
  %b3 = load volatile i8, ptr %p3
  %b4 = load volatile i8, ptr %p4
  %s1 = add i8 %b0, %b1
  %s2 = add i8 %s1, %b2
  %s3 = add i8 %s2, %b3
  %s4 = add i8 %s3, %b4
  ret i8 %s4
}

define internal void @task() noinline noreturn nounwind {
  %r0 = call i8 @work(i8 2)
  store volatile i8 %r0, ptr getelementptr (i8, ptr @results, i16 3)
  %r1 = call i8 @work(i8 4)
  store volatile i8 %r1, ptr getelementptr (i8, ptr @results, i16 4)
  %r2 = call i8 @work(i8 6)
  store volatile i8 %r2, ptr getelementptr (i8, ptr @results, i16 5)
  br label %idle
idle:
  call void asm sideeffect "lcall __switch", "~{a},~{b},~{psw},~{dptr},~{r0},~{r1},~{r2},~{r3},~{r4},~{r5},~{r6},~{r7},~{im0},~{im1},~{im2},~{im3},~{im4},~{im5},~{im6},~{im7},~{im8},~{im9},~{im10},~{im11},~{im12},~{im13},~{im14},~{im15},~{im16},~{im17},~{im18},~{im19},~{im20},~{im21},~{im22},~{im23},~{memory}"() "mcs51-task-switch"
  br label %idle
}

define void @run_tests() nounwind {
  store volatile i16 ptrtoint (ptr @task to i16), ptr addrspace(2) @stack
  %sp = ptrtoint ptr addrspace(2) @stack to i8
  %top = add i8 %sp, 1
  store volatile i8 %top, ptr addrspace(1) @other
  %r0 = call i8 @work(i8 1)
  store volatile i8 %r0, ptr getelementptr (i8, ptr @results, i16 0)
  %r1 = call i8 @work(i8 3)
  store volatile i8 %r1, ptr getelementptr (i8, ptr @results, i16 1)
  %r2 = call i8 @work(i8 5)
  store volatile i8 %r2, ptr getelementptr (i8, ptr @results, i16 2)
  call void asm sideeffect "lcall __switch", "~{a},~{b},~{psw},~{dptr},~{r0},~{r1},~{r2},~{r3},~{r4},~{r5},~{r6},~{r7},~{im0},~{im1},~{im2},~{im3},~{im4},~{im5},~{im6},~{im7},~{im8},~{im9},~{im10},~{im11},~{im12},~{im13},~{im14},~{im15},~{im16},~{im17},~{im18},~{im19},~{im20},~{im21},~{im22},~{im23},~{memory}"() "mcs51-task-switch"
  %o0 = load volatile i8, ptr getelementptr (i8, ptr @results, i16 0)
  store volatile i8 %o0, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4))
  %o1 = load volatile i8, ptr getelementptr (i8, ptr @results, i16 1)
  store volatile i8 %o1, ptr addrspace(4) inttoptr (i16 31745 to ptr addrspace(4))
  %o2 = load volatile i8, ptr getelementptr (i8, ptr @results, i16 2)
  store volatile i8 %o2, ptr addrspace(4) inttoptr (i16 31746 to ptr addrspace(4))
  %o3 = load volatile i8, ptr getelementptr (i8, ptr @results, i16 3)
  store volatile i8 %o3, ptr addrspace(4) inttoptr (i16 31747 to ptr addrspace(4))
  %o4 = load volatile i8, ptr getelementptr (i8, ptr @results, i16 4)
  store volatile i8 %o4, ptr addrspace(4) inttoptr (i16 31748 to ptr addrspace(4))
  %o5 = load volatile i8, ptr getelementptr (i8, ptr @results, i16 5)
  store volatile i8 %o5, ptr addrspace(4) inttoptr (i16 31749 to ptr addrspace(4))
  ret void
}
