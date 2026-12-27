#pragma once
#include <stddef.h>
#define EXIT_SUCCESS 0
#define EXIT_FAILURE 1
_Noreturn void abort(void);
_Noreturn void exit(int);
void *malloc(size_t);
void *calloc(size_t, size_t);
void free(void *);
int abs(int);
long labs(long);
int atoi(const char *);
unsigned long strtoul(const char *, char **, int);
