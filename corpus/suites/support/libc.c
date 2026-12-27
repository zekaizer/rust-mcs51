/* What the C tests need of a C library, built with the compiler under test as one module with the test. Three users: the
   8051, INTERPRET, the interpreter of LLVM (exit, malloc, printf and puts are part of it), and __SDCC, the reference
   compiler, whose own library has some of the functions.
   Output is not kept but hashed: XDATA 0x7C04 hash, 0x7C06 length, 0x7C08 the first 240 characters. */
#include <stdarg.h>
#include <stddef.h>
#ifdef __SDCC
#define XMEM __xdata
#define NORETURN
#else
#define XMEM __attribute__((address_space(4)))
#define NORETURN __attribute__((noreturn))
#endif

#ifdef __SDCC
int test_main(void);
#else
int test_main();
#endif

#ifndef __SDCC
extern void __external_assert(unsigned line) NORETURN;
extern void __external_exit(unsigned code) NORETURN;
#endif

#ifdef INTERPRET
extern void exit(int) NORETURN;
extern void __external_putc(int);
int putchar(int c) { __external_putc(c); return c; }
#else
#define OUT ((volatile XMEM unsigned char *)0x7C00)
#ifdef __SDCC   /* the part of external.ll */
void halt(void) { for (;;); }
static void stop(char kind, unsigned code) { OUT[0] = kind; OUT[1] = code; OUT[2] = code >> 8; halt(); }
void __external_assert(unsigned line) { stop('A', line); }
void __external_exit(unsigned code) { stop('X', code); }
void external_main(void);
void main(void)
{
    unsigned char k;
    for (k = 1; k < 8; k++) OUT[k] = 0;
    OUT[0] = 'S';
    external_main();
    stop('E', 0);
}
#endif
void exit(int code) { __external_exit(code); }
void abort(void) { __external_assert(0); }
int putchar(int c)
{
    unsigned hash = OUT[4] | (unsigned)OUT[5] << 8, length = OUT[6] | (unsigned)OUT[7] << 8;
    if (length < 240) OUT[8 + length] = c;
    hash = (hash << 5 | hash >> 11) ^ (unsigned char)c;
    length++;
    OUT[4] = hash; OUT[5] = hash >> 8;
    OUT[6] = length; OUT[7] = length >> 8;
    return c;
}
#ifdef __SDCC
__xdata
#endif
static char heap[2048];
static unsigned used;
void *malloc(size_t size)
{
    void *p = heap + used;
    if (size > sizeof heap - used) return NULL;
    used += size;
    return p;
}
void free(void *p) { (void)p; }
void *calloc(size_t n, size_t size)
{
    size_t k;
    char *p = malloc(n * size);
    if (p) for (k = 0; k < n * size; k++) p[k] = 0;
    return p;
}
#endif

void external_main(void)
{
#ifdef __SDCC
    int code = test_main();
#ifdef NO_RESULT    /* SDCC does not add the `return 0` that the end of main stands for */
    code = 0;
#endif
#else
    int code = test_main(1, 0);
#endif
    if (code) exit(code);
}

/* SDCC regression tests, fwk/include/testfwk.h. */
int __numTests;
void __fail(const char *message, const char *condition, const char *file, int line)
{
    (void)message; (void)condition; (void)file;
    __external_assert(line);
}
void __prints(const char *s) { (void)s; }
void __printd(int n) { (void)n; }
void __printu(unsigned n) { (void)n; }

#ifdef __SDCC
void __printf(const char *format, ...) { (void)format; }
#define REST , ...
#define START va_list args; va_start(args, f);
#define NEXT(type) va_arg(args, type)
#define TEXT NEXT(const char *)
#define ADDRESS NEXT(void *)
#else
/* Our compiler has no variable arguments. suites/c.py stores those of a call to a function of this file in __arguments,
   one after the other, and passes pointers through __text: a constant is in CODE, but a string of `format` can only be
   in one memory. The pointers themselves, for %p, are in __addresses. */
void __printf(const char *format) { (void)format; }
char __arguments[96];
void *__addresses[16];
static unsigned char taken, pointers;
static void *take(unsigned char size) { void *p = __arguments + taken; taken += size; return p; }
static char texts[512];
static unsigned used;
static void add(char c)
{
    if (used == sizeof texts) exit(75);
    texts[used++] = c;
}
char *__text(const char *s)
{
    char *copy = texts + used;
    if (s) while (*s) add(*s++);
    else for (unsigned char i = 0; i < 6; i++) add("(null)"[i]);
    add(0);
    return copy;
}
#define REST
#define START taken = 0; pointers = 0; used = 0;
#define NEXT(type) (*(type *)take(sizeof(type)))
#define TEXT (pointers++, NEXT(const char *))
#define ADDRESS (NEXT(const char *), __addresses[pointers++])
#endif

#ifndef INTERPRET
/* A test of compiler-rt that does not apply says "skipped". */
static void skip(const char *s)
{
    if (s[0] == 's' && s[1] == 'k' && s[2] == 'i' && s[3] == 'p' && s[4] == 'p') exit(77);
}

int puts(const char *s)
{
    skip(s);
    while (*s) putchar(*s++);
    putchar('\n');
    return 0;
}

static char *to;    /* where the characters go; NULL is standard output */
static size_t room, written;
static void out(char c)
{
    if (!to) putchar(c);
    else if (written + 1 < room) to[written] = c;
    written++;
}

static char digit(unsigned char d, char size) { return d < 10 ? d + '0' : d - 10 + (size == 'X' ? 'A' : 'a'); }

/* Divides `value` by base and returns the rest. By hand, because SDCC has no 64-bit division here. */
static unsigned long long value;
static unsigned char divide(unsigned char base)
{
    unsigned char rest = 0, k;
    for (k = 0; k < 64; k++) {
        rest = rest << 1 | (unsigned char)(value >> 63);
        value <<= 1;
        if (rest >= base) { rest -= base; value |= 1; }
    }
    return rest;
}

#ifdef __SDCC
static int format(const char *f, va_list args)
#define FORMAT(f) format(f, args)
#else
static int format(const char *f)
#define FORMAT(f) format(f)
#endif
{
    for (written = 0; *f; f++) {
        static char digits[24];
        char sign = 0, pad = ' ', left = 0, plus = 0, alternate = 0, longs = 0, shorts = 0, size;
        const char *s = digits;
        int width = 0, precision = -1, length = 0, zeros = 0;
        unsigned long long v;
        unsigned char base = 10, k = sizeof digits;
        if (*f != '%') { out(*f); continue; }
        for (f++;; f++)
            if (*f == '-') left = 1;
            else if (*f == '0') pad = '0';
            else if (*f == '+' || *f == ' ') plus = *f;
            else if (*f == '#') alternate = 1;
            else break;
        if (*f == '*') { width = NEXT(int); f++; if (width < 0) { left = 1; width = -width; } }
        else while (*f >= '0' && *f <= '9') width = width * 10 + *f++ - '0';
        if (*f == '.') {
            precision = 0;
            if (*++f == '*') { precision = NEXT(int); f++; }
            else while (*f >= '0' && *f <= '9') precision = precision * 10 + *f++ - '0';
        }
        for (;; f++)
            if (*f == 'l') longs++;
            else if (*f == 'j') longs = 2;
            else if (*f == 'h') shorts++;
            else if (*f != 'z' && *f != 't') break;
        size = *f;
        if (size == '%') { out('%'); continue; }
        if (size == 'c') { digits[0] = NEXT(int); length = 1; pad = ' '; }
        else if (size == 's') {
            s = TEXT;
#ifdef __SDCC
            if (!s) s = "(null)";
#endif
            while (s[length] && (precision < 0 || length < precision)) length++;
            pad = ' ';
        } else {
            if (size == 'd' || size == 'i') {
                long long n = longs > 1 ? NEXT(long long) : longs == 1 ? NEXT(long) : NEXT(int);
                if (shorts == 2) n = (signed char)n;
                if (n < 0) { sign = '-'; v = -(unsigned long long)n; } else { sign = plus; v = n; }
            } else if (size == 'p') { v = (size_t)ADDRESS; base = 16; alternate = 1; }
            else {
                v = longs > 1 ? NEXT(unsigned long long) : longs == 1 ? NEXT(unsigned long) : NEXT(unsigned);
                if (shorts == 2) v = (unsigned char)v;
                if (size == 'o') base = 8;
                else if (size == 'x' || size == 'X') base = 16;
                else if (size != 'u') exit(76); /* no floating point */
            }
            if (v || precision != 0) {
                unsigned long w;
                for (value = v; value >> 32; ) digits[--k] = digit(divide(base), size);
                w = value;
                do { digits[--k] = digit(w % base, size); w /= base; } while (w);
            }
            s = digits + k;
            length = sizeof digits - k;
            if (precision > length) zeros = precision - length;
            if (precision >= 0) pad = ' ';
            if (alternate && base == 8 && *s != '0' && !zeros) zeros = 1;
            if (!(alternate && base == 16 && (length != 1 || *s != '0'))) alternate = 0;
        }
        if (size == 'c' || size == 's') alternate = 0;
        width -= length + zeros + (sign != 0) + 2 * alternate;
        if (!left && pad == ' ') for (; width > 0; width--) out(' ');
        if (sign) out(sign);
        if (alternate) { out('0'); out(size == 'X' ? 'X' : 'x'); }
        if (!left) for (; width > 0; width--) out('0');
        for (; zeros > 0; zeros--) out('0');
        for (; length > 0; length--) out(*s++);
        for (; width > 0; width--) out(' ');
    }
    return written;
}

static int print(char *buffer, size_t size, int n)
{
    if (size) buffer[(size_t)n < size ? (size_t)n : size - 1] = 0;
    return n;
}
int printf(const char *f REST)
{
    START
    skip(f);
    to = NULL;
    return FORMAT(f);
}
int fprintf(void *file, const char *f REST)
{
    START
    to = NULL;
    return (size_t)file == 1 ? FORMAT(f) : 0;
}
int snprintf(char *buffer, size_t size, const char *f REST)
{
    START
    to = buffer; room = size;
    return print(buffer, size, FORMAT(f));
}
int sprintf(char *buffer, const char *f REST)
{
    START
    to = buffer; room = 0x7fff;
    return print(buffer, room, FORMAT(f));
}
#ifdef __SDCC
int vprintf(const char *f, va_list args) { to = NULL; return format(f, args); }
int vsnprintf(char *buffer, size_t size, const char *f, va_list args)
{
    to = buffer; room = size;
    return print(buffer, size, format(f, args));
}
#endif
#endif

/* What clang makes of an fprintf without values. */
int fputc(int c, void *file) { if ((size_t)file == 1) putchar(c); return c; }
int fputs(const char *s, void *file) { while (*s) fputc(*s++, file); return 0; }
size_t fwrite(const void *p, size_t size, size_t n, void *file)
{
    for (size_t k = 0; k < size * n; k++) fputc(((const char *)p)[k], file);
    return n;
}

int abs(int n) { return n < 0 ? -n : n; }
long labs(long n) { return n < 0 ? -n : n; }
int isdigit(int c) { return c >= '0' && c <= '9'; }
int isupper(int c) { return c >= 'A' && c <= 'Z'; }
int islower(int c) { return c >= 'a' && c <= 'z'; }
int isalpha(int c) { return isupper(c) || islower(c); }
int isalnum(int c) { return isalpha(c) || isdigit(c); }
int isxdigit(int c) { return isdigit(c) || (c >= 'a' && c <= 'f') || (c >= 'A' && c <= 'F'); }
int isspace(int c) { return c == ' ' || (c >= 9 && c <= 13); }
int isprint(int c) { return c >= 32 && c < 127; }
int toupper(int c) { return islower(c) ? c - 32 : c; }
int tolower(int c) { return isupper(c) ? c + 32 : c; }
int atoi(const char *s)
{
    int n = 0, minus = 0;
    while (isspace(*s)) s++;
    if (*s == '-' || *s == '+') minus = *s++ == '-';
    while (isdigit(*s)) n = n * 10 + *s++ - '0';
    return minus ? -n : n;
}
unsigned long strtoul(const char *restrict s, char **restrict end, int base)
{
    unsigned long n = 0;
    if ((base == 0 || base == 16) && s[0] == '0' && (s[1] | 32) == 'x') { s += 2; base = 16; }
    else if (base == 0) base = *s == '0' ? 8 : 10;
    for (;; s++) {
        int d = isdigit(*s) ? *s - '0' : isalpha(*s) ? (*s | 32) - 'a' + 10 : base;
        if (d >= base) break;
        n = n * base + d;
    }
    if (end) *end = (char *)s;
    return n;
}

#ifndef __SDCC
char *strchr(const char *s, int c)
{
    for (;; s++) { if (*s == (char)c) return (char *)s; if (!*s) return NULL; }
}
char *strrchr(const char *s, int c)
{
    const char *found = NULL;
    do if (*s == (char)c) found = s; while (*s++);
    return (char *)found;
}
void *memchr(const void *p, int c, size_t n)
{
    const unsigned char *s = p;
    for (; n; n--, s++) if (*s == (unsigned char)c) return (void *)s;
    return NULL;
}
void *mempcpy(void *restrict d, const void *restrict s, size_t n)
{
    unsigned char *a = d;
    const unsigned char *b = s;
    while (n--) *a++ = *b++;
    return a;
}
char *stpcpy(char *restrict d, const char *restrict s) { while ((*d = *s)) { d++; s++; } return d; }
void *memcpy(void *restrict d, const void *restrict s, size_t n) { mempcpy(d, s, n); return d; }
void *memmove(void *d, const void *s, size_t n)
{
    unsigned char *a = d;
    const unsigned char *b = s;
    if ((size_t)a < (size_t)b) while (n--) *a++ = *b++;
    else while (n--) a[n] = b[n];
    return d;
}
void *memset(void *d, int c, size_t n) { unsigned char *a = d; while (n--) *a++ = c; return d; }
int memcmp(const void *p, const void *q, size_t n)
{
    const unsigned char *a = p, *b = q;
    for (; n; n--, a++, b++) if (*a != *b) return *a - *b;
    return 0;
}
size_t strlen(const char *s) { size_t n = 0; while (s[n]) n++; return n; }
char *strcpy(char *restrict d, const char *restrict s) { stpcpy(d, s); return d; }
char *strcat(char *restrict d, const char *restrict s) { stpcpy(d + strlen(d), s); return d; }
int strcmp(const char *a, const char *b)
{
    while (*a && *a == *b) a++, b++;
    return (unsigned char)*a - (unsigned char)*b;
}
int strncmp(const char *a, const char *b, size_t n)
{
    for (; n; n--, a++, b++) if (*a != *b || !*a) return (unsigned char)*a - (unsigned char)*b;
    return 0;
}
char *strncpy(char *restrict d, const char *restrict s, size_t n)
{
    size_t k = 0;
    for (; k < n && s[k]; k++) d[k] = s[k];
    for (; k < n; k++) d[k] = 0;
    return d;
}
char *strncat(char *restrict d, const char *restrict s, size_t n)
{
    char *e = d + strlen(d);
    while (n-- && *s) *e++ = *s++;
    *e = 0;
    return d;
}
#endif
