#include <t51.h>

void main(void)
{
    rs_init();
    /* Caller state as vendor FW might have it: bank 1, carry set, live A/B/DPTR/R2-R7. */
    __asm
        mov  psw,#0x08
        mov  r2,#0x22
        mov  r3,#0x33
        mov  r4,#0x44
        mov  r5,#0x55
        mov  r6,#0x66
        mov  r7,#0x77
        mov  b,#0x5B
        mov  dptr,#0x1234
        mov  a,#0xA5
        setb c
        mov  0x7F,sp
        lcall _rs_hook_entry
        push acc
        push psw
        push dpl
        push dph
        mov  a,b
        mov  dptr,#0x7E00
        movx @dptr,a
        inc  dptr
        mov  a,r2
        movx @dptr,a
        inc  dptr
        mov  a,r3
        movx @dptr,a
        inc  dptr
        mov  a,r4
        movx @dptr,a
        inc  dptr
        mov  a,r5
        movx @dptr,a
        inc  dptr
        mov  a,r6
        movx @dptr,a
        inc  dptr
        mov  a,r7
        movx @dptr,a
        inc  dptr
        pop  acc
        movx @dptr,a
        inc  dptr
        pop  acc
        movx @dptr,a
        inc  dptr
        pop  acc
        movx @dptr,a
        inc  dptr
        pop  acc
        movx @dptr,a
        inc  dptr
        mov  a,sp
        movx @dptr,a
        inc  dptr
        mov  a,0x7F
        movx @dptr,a
        mov  psw,#0x00
    __endasm;
    halt();
}
