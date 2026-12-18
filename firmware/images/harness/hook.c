#include <t51.h>

void rs_hook(void);

void main(void)
{
    rs_init();
    rs_hook();
    halt();
}
