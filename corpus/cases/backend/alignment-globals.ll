; RUN: => 00 00 00 00 00 00 00 00 00 00
; A global lies where its alignment asks for, in each memory. The low bits of each address, read back from memory: the
; optimizer knows them. A byte before two objects of three bytes, so that they are not aligned by chance.
target datalayout = "e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16"
target triple = "mcs51"
@address = internal addrspace(4) global i16 0
@odd0 = internal global i8 1
@data0_4 = internal global [3 x i8] c"abc", align 4
@bss0_2 = internal global [3 x i8] zeroinitializer, align 2
@odd1 = internal addrspace(1) global i8 1
@data1_4 = internal addrspace(1) global [3 x i8] c"abc", align 4
@bss1_2 = internal addrspace(1) global [3 x i8] zeroinitializer, align 2
@odd2 = internal addrspace(2) global i8 1
@data2_4 = internal addrspace(2) global [3 x i8] c"abc", align 4
@bss2_2 = internal addrspace(2) global [3 x i8] zeroinitializer, align 2
@odd4 = internal addrspace(4) global i8 1
@data4_4 = internal addrspace(4) global [3 x i8] c"abc", align 4
@bss4_2 = internal addrspace(4) global [3 x i8] zeroinitializer, align 2
@odd5 = internal addrspace(5) constant i8 1
@data5_4 = internal addrspace(5) constant [3 x i8] c"abc", align 4
@data5_2 = internal addrspace(5) constant [3 x i8] c"abc", align 2
define void @run_tests() {
  %o0 = load volatile i8, ptr @odd0
  store volatile i16 ptrtoint (ptr @data0_4 to i16), ptr addrspace(4) @address
  %a0 = load volatile i8, ptr addrspace(4) @address
  %low0 = and i8 %a0, 3
  store volatile i8 %low0, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4))
  store volatile i16 ptrtoint (ptr @bss0_2 to i16), ptr addrspace(4) @address
  %a1 = load volatile i8, ptr addrspace(4) @address
  %low1 = and i8 %a1, 1
  store volatile i8 %low1, ptr addrspace(4) inttoptr (i16 31745 to ptr addrspace(4))
  %o1 = load volatile i8, ptr addrspace(1) @odd1
  store volatile i8 ptrtoint (ptr addrspace(1) @data1_4 to i8), ptr addrspace(4) @address
  %a2 = load volatile i8, ptr addrspace(4) @address
  %low2 = and i8 %a2, 3
  store volatile i8 %low2, ptr addrspace(4) inttoptr (i16 31746 to ptr addrspace(4))
  store volatile i8 ptrtoint (ptr addrspace(1) @bss1_2 to i8), ptr addrspace(4) @address
  %a3 = load volatile i8, ptr addrspace(4) @address
  %low3 = and i8 %a3, 1
  store volatile i8 %low3, ptr addrspace(4) inttoptr (i16 31747 to ptr addrspace(4))
  %o2 = load volatile i8, ptr addrspace(2) @odd2
  store volatile i8 ptrtoint (ptr addrspace(2) @data2_4 to i8), ptr addrspace(4) @address
  %a4 = load volatile i8, ptr addrspace(4) @address
  %low4 = and i8 %a4, 3
  store volatile i8 %low4, ptr addrspace(4) inttoptr (i16 31748 to ptr addrspace(4))
  store volatile i8 ptrtoint (ptr addrspace(2) @bss2_2 to i8), ptr addrspace(4) @address
  %a5 = load volatile i8, ptr addrspace(4) @address
  %low5 = and i8 %a5, 1
  store volatile i8 %low5, ptr addrspace(4) inttoptr (i16 31749 to ptr addrspace(4))
  %o4 = load volatile i8, ptr addrspace(4) @odd4
  store volatile i16 ptrtoint (ptr addrspace(4) @data4_4 to i16), ptr addrspace(4) @address
  %a6 = load volatile i8, ptr addrspace(4) @address
  %low6 = and i8 %a6, 3
  store volatile i8 %low6, ptr addrspace(4) inttoptr (i16 31750 to ptr addrspace(4))
  store volatile i16 ptrtoint (ptr addrspace(4) @bss4_2 to i16), ptr addrspace(4) @address
  %a7 = load volatile i8, ptr addrspace(4) @address
  %low7 = and i8 %a7, 1
  store volatile i8 %low7, ptr addrspace(4) inttoptr (i16 31751 to ptr addrspace(4))
  %o5 = load volatile i8, ptr addrspace(5) @odd5
  store volatile i16 ptrtoint (ptr addrspace(5) @data5_4 to i16), ptr addrspace(4) @address
  %a8 = load volatile i8, ptr addrspace(4) @address
  %low8 = and i8 %a8, 3
  store volatile i8 %low8, ptr addrspace(4) inttoptr (i16 31752 to ptr addrspace(4))
  store volatile i16 ptrtoint (ptr addrspace(5) @data5_2 to i16), ptr addrspace(4) @address
  %a9 = load volatile i8, ptr addrspace(4) @address
  %low9 = and i8 %a9, 1
  store volatile i8 %low9, ptr addrspace(4) inttoptr (i16 31753 to ptr addrspace(4))
  ret void
}
