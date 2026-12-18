#include <stdint.h>
void rs_init(void);
static const uint8_t tbl[16] = {
    0x3C, 0xC3, 0xF9, 0xD6, 0x00, 0x80, 0x19, 0x0C,
    0x05, 0x0D, 0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC,
};
void halt(void) { while (1) ; }
void main(void)
{
    volatile __xdata uint8_t *in = (volatile __xdata uint8_t *)0x7D00;
    uint8_t i;
    rs_init();
    for (i = 0; i < 16; i++)
        in[i] = tbl[i];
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
