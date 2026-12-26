/* The functions of the C library that follow a plain pointer: called by name, through a pointer, and with a constant in
   program memory. */
// RUN: => 5555555555555555015561626355555555015561616263555555616162636355555500ff0104000161620063635555556162616263555555616200000055555561626162636400556162616263000055ff01ff0001
// RUN: -DPOINTER => 5555555555555555015561626355555555015561616263555555616162636355555500ff0104000161620063635555556162616263555555616200000055555561626162636400556162616263000055ff01ff0001
// The library is outside of the module, so nothing makes a copy of strlen for constants.
// REJECT: -DCONSTANT => passes a plain pointer to constant
// REJECT: -DPOINTER -DCONSTANT => constant
#include "io.h"
typedef uint16_t size;
void *memcpy(void *, const void *, size);
void *memmove(void *, const void *, size);
void *memset(void *, int, size);
int memcmp(const void *, const void *, size);
size strlen(const char *);
char *strcpy(char *, const char *);
char *strncpy(char *, const char *, size);
char *strcat(char *, const char *);
char *strncat(char *, const char *, size);
int strcmp(const char *, const char *);
int strncmp(const char *, const char *, size);

#ifdef POINTER
#define F(name) (*(__typeof__(&name) volatile *)&name##_at)
#define AT(name) static __typeof__(&name) volatile name##_at = name;
AT(memcpy) AT(memmove) AT(memset) AT(memcmp) AT(strlen) AT(strcpy) AT(strncpy) AT(strcat) AT(strncat) AT(strcmp) AT(strncmp)
#else
#define F(name) name
#endif

#ifdef CONSTANT
#define TEXT const char
#else
#define TEXT char
#endif
static TEXT abcd[] = "abcd";
static TEXT abce[] = "abce";
static TEXT ab[] = "ab";
static char to[12];

static NOINLINE void show(void) {
  for (uint8_t i = 0; i != 8; ++i)
    put(to[i]);
}
static int8_t sign(int x) { return (x > 0) - (x < 0); }

void run_tests(void) {
  volatile size n = 3;
  volatile uint8_t byte = 0x55;
  F(memset)(to, byte, n + 7);
  show();
  put(F(memcpy)(to + 1, abcd, n) == to + 1);
  show();
  put(F(memmove)(to + 2, to + 1, n) == to + 2);
  show();
  F(memmove)(to, to + 1, n + 1);
  show();
  put(sign(F(memcmp)(abcd, abce, n)));
  put(sign(F(memcmp)(abcd, abce, n + 1)));
  put(sign(F(memcmp)(abce, abcd, n + 1)));
  put(F(strlen)(abcd));
  put(F(strlen)(ab + n - 1));
  put(F(strcpy)(to, ab) == to);
  show();
  F(strncpy)(to + 2, abcd, n);
  show();
  F(strncpy)(to, ab, n + 2);
  show();
  F(strcat)(to, abcd);
  show();
  F(strcpy)(to, ab);
  F(strncat)(to, abcd, n);
  show();
  put(sign(F(strcmp)(abcd, abce)));
  put(sign(F(strcmp)(abcd, ab)));
  put(sign(F(strcmp)(ab, abcd)));
  put(sign(F(strncmp)(abcd, abce, n)));
  put(sign(F(strncmp)(abce, abcd, n + 1)));
}
