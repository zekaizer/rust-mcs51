; RUN: => 11 12 13 14 15 21 22 31 32 41 42 51 52 53 54 61 62 63 64 62 63 5e 1e 9f a0 9f 9f 90 5e 1e 9f a0 9f 9f 90 77 77 55
; Internal RAM on both sides of 0x80, at constant addresses and through a pointer whose address nobody knows. From
; 0x80 on a direct address is a special function register: 0x81 is SP, 0x82 DPL and 0x90 P1, which has to keep its
; value to the end.
target triple = "mcs51"
define i8 @peek(i8 %a) noinline {
  %p = inttoptr i8 %a to ptr addrspace(2)
  %v = load volatile i8, ptr addrspace(2) %p
  ret i8 %v
}
define void @poke(i8 %a, i8 %v) noinline {
  %p = inttoptr i8 %a to ptr addrspace(2)
  store volatile i8 %v, ptr addrspace(2) %p
  ret void
}
define void @run_tests() {
  store volatile i8 85, ptr addrspace(7) inttoptr (i8 -112 to ptr addrspace(7))
  ; Bytes.
  store volatile i8 17, ptr addrspace(2) inttoptr (i8 126 to ptr addrspace(2))
  store volatile i8 18, ptr addrspace(2) inttoptr (i8 127 to ptr addrspace(2))
  store volatile i8 19, ptr addrspace(2) inttoptr (i8 -128 to ptr addrspace(2))
  store volatile i8 20, ptr addrspace(2) inttoptr (i8 -127 to ptr addrspace(2))
  store volatile i8 21, ptr addrspace(2) inttoptr (i8 -112 to ptr addrspace(2))
  %v1 = call i8 @peek(i8 126)
  store volatile i8 %v1, ptr addrspace(4) inttoptr (i16 31744 to ptr addrspace(4))
  %v2 = call i8 @peek(i8 127)
  store volatile i8 %v2, ptr addrspace(4) inttoptr (i16 31745 to ptr addrspace(4))
  %v3 = call i8 @peek(i8 -128)
  store volatile i8 %v3, ptr addrspace(4) inttoptr (i16 31746 to ptr addrspace(4))
  %v4 = call i8 @peek(i8 -127)
  store volatile i8 %v4, ptr addrspace(4) inttoptr (i16 31747 to ptr addrspace(4))
  %v5 = call i8 @peek(i8 -112)
  store volatile i8 %v5, ptr addrspace(4) inttoptr (i16 31748 to ptr addrspace(4))
  ; Values of two and four bytes, some of them on both sides.
  store volatile i16 8737, ptr addrspace(2) inttoptr (i8 126 to ptr addrspace(2))
  %v6 = call i8 @peek(i8 126)
  store volatile i8 %v6, ptr addrspace(4) inttoptr (i16 31749 to ptr addrspace(4))
  %v7 = call i8 @peek(i8 127)
  store volatile i8 %v7, ptr addrspace(4) inttoptr (i16 31750 to ptr addrspace(4))
  store volatile i16 12849, ptr addrspace(2) inttoptr (i8 127 to ptr addrspace(2))
  %v8 = call i8 @peek(i8 127)
  store volatile i8 %v8, ptr addrspace(4) inttoptr (i16 31751 to ptr addrspace(4))
  %v9 = call i8 @peek(i8 -128)
  store volatile i8 %v9, ptr addrspace(4) inttoptr (i16 31752 to ptr addrspace(4))
  store volatile i16 16961, ptr addrspace(2) inttoptr (i8 -128 to ptr addrspace(2))
  %v10 = call i8 @peek(i8 -128)
  store volatile i8 %v10, ptr addrspace(4) inttoptr (i16 31753 to ptr addrspace(4))
  %v11 = call i8 @peek(i8 -127)
  store volatile i8 %v11, ptr addrspace(4) inttoptr (i16 31754 to ptr addrspace(4))
  store volatile i32 1414746705, ptr addrspace(2) inttoptr (i8 126 to ptr addrspace(2))
  %v12 = call i8 @peek(i8 126)
  store volatile i8 %v12, ptr addrspace(4) inttoptr (i16 31755 to ptr addrspace(4))
  %v13 = call i8 @peek(i8 127)
  store volatile i8 %v13, ptr addrspace(4) inttoptr (i16 31756 to ptr addrspace(4))
  %v14 = call i8 @peek(i8 -128)
  store volatile i8 %v14, ptr addrspace(4) inttoptr (i16 31757 to ptr addrspace(4))
  %v15 = call i8 @peek(i8 -127)
  store volatile i8 %v15, ptr addrspace(4) inttoptr (i16 31758 to ptr addrspace(4))
  call void @poke(i8 126, i8 97)
  call void @poke(i8 127, i8 98)
  call void @poke(i8 -128, i8 99)
  call void @poke(i8 -127, i8 100)
  %v16 = load volatile i32, ptr addrspace(2) inttoptr (i8 126 to ptr addrspace(2))
  %v17 = lshr i32 %v16, 0
  %v18 = trunc i32 %v17 to i8
  store volatile i8 %v18, ptr addrspace(4) inttoptr (i16 31759 to ptr addrspace(4))
  %v19 = lshr i32 %v16, 8
  %v20 = trunc i32 %v19 to i8
  store volatile i8 %v20, ptr addrspace(4) inttoptr (i16 31760 to ptr addrspace(4))
  %v21 = lshr i32 %v16, 16
  %v22 = trunc i32 %v21 to i8
  store volatile i8 %v22, ptr addrspace(4) inttoptr (i16 31761 to ptr addrspace(4))
  %v23 = lshr i32 %v16, 24
  %v24 = trunc i32 %v23 to i8
  store volatile i8 %v24, ptr addrspace(4) inttoptr (i16 31762 to ptr addrspace(4))
  %v25 = load volatile i16, ptr addrspace(2) inttoptr (i8 127 to ptr addrspace(2))
  %v26 = lshr i16 %v25, 8
  %v27 = trunc i16 %v25 to i8
  store volatile i8 %v27, ptr addrspace(4) inttoptr (i16 31763 to ptr addrspace(4))
  %v28 = trunc i16 %v26 to i8
  store volatile i8 %v28, ptr addrspace(4) inttoptr (i16 31764 to ptr addrspace(4))
  ; A read, a change and a write, below and at 0x80.
  call void @poke(i8 127, i8 90)
  %v29 = load volatile i8, ptr addrspace(2) inttoptr (i8 127 to ptr addrspace(2))
  %v30 = or i8 %v29, 4
  store volatile i8 %v30, ptr addrspace(2) inttoptr (i8 127 to ptr addrspace(2))
  %v31 = call i8 @peek(i8 127)
  store volatile i8 %v31, ptr addrspace(4) inttoptr (i16 31765 to ptr addrspace(4))
  %v32 = load volatile i8, ptr addrspace(2) inttoptr (i8 127 to ptr addrspace(2))
  %v33 = and i8 %v32, 63
  store volatile i8 %v33, ptr addrspace(2) inttoptr (i8 127 to ptr addrspace(2))
  %v34 = call i8 @peek(i8 127)
  store volatile i8 %v34, ptr addrspace(4) inttoptr (i16 31766 to ptr addrspace(4))
  %v35 = load volatile i8, ptr addrspace(2) inttoptr (i8 127 to ptr addrspace(2))
  %v36 = xor i8 %v35, -127
  store volatile i8 %v36, ptr addrspace(2) inttoptr (i8 127 to ptr addrspace(2))
  %v37 = call i8 @peek(i8 127)
  store volatile i8 %v37, ptr addrspace(4) inttoptr (i16 31767 to ptr addrspace(4))
  %v38 = load volatile i8, ptr addrspace(2) inttoptr (i8 127 to ptr addrspace(2))
  %v39 = add i8 %v38, 1
  store volatile i8 %v39, ptr addrspace(2) inttoptr (i8 127 to ptr addrspace(2))
  %v40 = call i8 @peek(i8 127)
  store volatile i8 %v40, ptr addrspace(4) inttoptr (i16 31768 to ptr addrspace(4))
  %v41 = load volatile i8, ptr addrspace(2) inttoptr (i8 127 to ptr addrspace(2))
  %v42 = add i8 %v41, -1
  store volatile i8 %v42, ptr addrspace(2) inttoptr (i8 127 to ptr addrspace(2))
  %v43 = call i8 @peek(i8 127)
  store volatile i8 %v43, ptr addrspace(4) inttoptr (i16 31769 to ptr addrspace(4))
  %v44 = load volatile i8, ptr addrspace(2) inttoptr (i8 127 to ptr addrspace(2))
  %v45 = or i8 %v44, -128
  store volatile i8 %v45, ptr addrspace(2) inttoptr (i8 127 to ptr addrspace(2))
  %v46 = call i8 @peek(i8 127)
  store volatile i8 %v46, ptr addrspace(4) inttoptr (i16 31770 to ptr addrspace(4))
  %v47 = load volatile i8, ptr addrspace(2) inttoptr (i8 127 to ptr addrspace(2))
  %v48 = and i8 %v47, -16
  store volatile i8 %v48, ptr addrspace(2) inttoptr (i8 127 to ptr addrspace(2))
  %v49 = call i8 @peek(i8 127)
  store volatile i8 %v49, ptr addrspace(4) inttoptr (i16 31771 to ptr addrspace(4))
  call void @poke(i8 -128, i8 90)
  %v50 = load volatile i8, ptr addrspace(2) inttoptr (i8 -128 to ptr addrspace(2))
  %v51 = or i8 %v50, 4
  store volatile i8 %v51, ptr addrspace(2) inttoptr (i8 -128 to ptr addrspace(2))
  %v52 = call i8 @peek(i8 -128)
  store volatile i8 %v52, ptr addrspace(4) inttoptr (i16 31772 to ptr addrspace(4))
  %v53 = load volatile i8, ptr addrspace(2) inttoptr (i8 -128 to ptr addrspace(2))
  %v54 = and i8 %v53, 63
  store volatile i8 %v54, ptr addrspace(2) inttoptr (i8 -128 to ptr addrspace(2))
  %v55 = call i8 @peek(i8 -128)
  store volatile i8 %v55, ptr addrspace(4) inttoptr (i16 31773 to ptr addrspace(4))
  %v56 = load volatile i8, ptr addrspace(2) inttoptr (i8 -128 to ptr addrspace(2))
  %v57 = xor i8 %v56, -127
  store volatile i8 %v57, ptr addrspace(2) inttoptr (i8 -128 to ptr addrspace(2))
  %v58 = call i8 @peek(i8 -128)
  store volatile i8 %v58, ptr addrspace(4) inttoptr (i16 31774 to ptr addrspace(4))
  %v59 = load volatile i8, ptr addrspace(2) inttoptr (i8 -128 to ptr addrspace(2))
  %v60 = add i8 %v59, 1
  store volatile i8 %v60, ptr addrspace(2) inttoptr (i8 -128 to ptr addrspace(2))
  %v61 = call i8 @peek(i8 -128)
  store volatile i8 %v61, ptr addrspace(4) inttoptr (i16 31775 to ptr addrspace(4))
  %v62 = load volatile i8, ptr addrspace(2) inttoptr (i8 -128 to ptr addrspace(2))
  %v63 = add i8 %v62, -1
  store volatile i8 %v63, ptr addrspace(2) inttoptr (i8 -128 to ptr addrspace(2))
  %v64 = call i8 @peek(i8 -128)
  store volatile i8 %v64, ptr addrspace(4) inttoptr (i16 31776 to ptr addrspace(4))
  %v65 = load volatile i8, ptr addrspace(2) inttoptr (i8 -128 to ptr addrspace(2))
  %v66 = or i8 %v65, -128
  store volatile i8 %v66, ptr addrspace(2) inttoptr (i8 -128 to ptr addrspace(2))
  %v67 = call i8 @peek(i8 -128)
  store volatile i8 %v67, ptr addrspace(4) inttoptr (i16 31777 to ptr addrspace(4))
  %v68 = load volatile i8, ptr addrspace(2) inttoptr (i8 -128 to ptr addrspace(2))
  %v69 = and i8 %v68, -16
  store volatile i8 %v69, ptr addrspace(2) inttoptr (i8 -128 to ptr addrspace(2))
  %v70 = call i8 @peek(i8 -128)
  store volatile i8 %v70, ptr addrspace(4) inttoptr (i16 31778 to ptr addrspace(4))
  ; From one byte to another.
  call void @poke(i8 125, i8 119)
  %v71 = load volatile i8, ptr addrspace(2) inttoptr (i8 125 to ptr addrspace(2))
  store volatile i8 %v71, ptr addrspace(2) inttoptr (i8 124 to ptr addrspace(2))
  %v72 = call i8 @peek(i8 124)
  store volatile i8 %v72, ptr addrspace(4) inttoptr (i16 31779 to ptr addrspace(4))
  %v73 = load volatile i8, ptr addrspace(2) inttoptr (i8 125 to ptr addrspace(2))
  store volatile i8 %v73, ptr addrspace(2) inttoptr (i8 -126 to ptr addrspace(2))
  %v74 = call i8 @peek(i8 -126)
  store volatile i8 %v74, ptr addrspace(4) inttoptr (i16 31780 to ptr addrspace(4))
  ; P1.
  %v75 = load volatile i8, ptr addrspace(7) inttoptr (i8 -112 to ptr addrspace(7))
  store volatile i8 %v75, ptr addrspace(4) inttoptr (i16 31781 to ptr addrspace(4))
  ret void
}
