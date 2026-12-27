/* Input and output of a case at fixed places in XDATA. Works whatever memory a plain pointer means. */
#ifndef CORPUS_IO_H
#define CORPUS_IO_H
#include <stdint.h>
#ifdef __SDCC
#define XDATA __xdata
#define NOINLINE
#else
#define XDATA __attribute__((address_space(4)))
#define NOINLINE __attribute__((noinline))
#endif
#define IN ((const volatile XDATA uint8_t *)0x7D00)  /* 16 bytes */
#define OUT ((volatile XDATA uint8_t *)0x7C00)       /* 256 bytes, compared when the program halts */
static uint8_t io_pos;
static void put(uint8_t v) { OUT[io_pos++] = v; }
static void put16(uint16_t v) { put(v); put(v >> 8); }
static uint16_t in16(uint8_t i) { return IN[i] | (uint16_t)IN[i + 1] << 8; }
#endif
