#pragma once
#include <stdarg.h>
#include <stddef.h>
int putchar(int);
int puts(const char *);
int printf(const char *, ...);
int vprintf(const char *, va_list);
int sprintf(char *, const char *, ...);
int snprintf(char *, size_t, const char *, ...);
int vsnprintf(char *, size_t, const char *, va_list);
typedef struct FILE FILE;
#define stdout ((FILE *)1)
#define stderr ((FILE *)2)
int fprintf(FILE *, const char *, ...);
#define fflush(file) 0
