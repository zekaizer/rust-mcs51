/* Blocks of bytes behind pointers that name their memory: a struct, a volatile one, and as many bytes as a variable says,
   for every pair of memories. */
// RUN: => 7e 7e aa 7e 7e aa 7e 7e aa 7e 7e aa 7e 7e aa 7e 7e aa 7e 7e aa 7e 7e aa 7e 7e aa 7e 7e aa 7e 7e aa 7e 7e aa 7e 7e aa 7e 7e aa 7e 7e aa 7e 7e aa 7e 7e aa 7e 7e aa 7e 7e aa 7e 7e aa 7e 7e aa 7e 7e aa 7e 7e aa 7e 7e aa 7e 7e aa 7e 7e aa 7e 7e aa 7e 7e aa 7e 7e aa 7e 7e aa 7e 7e 68 7e 7e 68 7e 7e 68 7e 7e 68 7e 7e 68 7e 7e 68 7e 7e 68 7e 7e 68 7e 7e 68 7e 7e 68 7e 7e 68 7e 7e 68 7e 7e 68 7e 7e 68 7e 7e 68 7e 7e 68 7e 7e 68 7e 7e 68 7e 7e 68 7e 7e 68 7e 7e 68 7e 7e 68 7e 7e 68 7e 7e 68 7e 7e 68 7e 7e 68 7e 7e 68 7e 7e 68 7e 7e 68 7e 7e 68
#include "io.h"
#define SPACE_plain
#define SPACE_data __attribute__((address_space(1)))
#define SPACE_idata __attribute__((address_space(2)))
#define SPACE_pdata __attribute__((address_space(3)))
#define SPACE_xdata __attribute__((address_space(4)))
#define SPACE_code __attribute__((address_space(5)))
#define P2 (*(volatile __attribute__((address_space(7))) uint8_t *)0xA0)  /* the upper half of an address in PDATA */
#define N 11
typedef struct { uint8_t v[N]; } S;

/* Each memory has a source, a destination with a byte on each side, and functions that access them byte by byte. Those take
   the lower half of internal RAM for what it is, a part of internal RAM. */
static S plain_from;
static uint8_t plain_to[N + 2];
static SPACE_data S data_from;
static SPACE_data uint8_t data_to[N + 2];
static SPACE_idata S idata_from;
static SPACE_idata uint8_t idata_to[N + 2];
static SPACE_xdata S xdata_from;
static SPACE_xdata uint8_t xdata_to[N + 2];
static SPACE_xdata uint8_t page[256] __attribute__((aligned(256)));
#define PAGE(AT) ((SPACE_pdata uint8_t *)(AT))
#define pdata_from (*(SPACE_pdata S *)PAGE(0x80))
#define pdata_to PAGE(0x10)
static const SPACE_code S code_from = { { 3, 20, 37, 54, 71, 88, 105, 122, 139, 156, 173 } };

#define MEMORY(M, BYTES)                                                                                 \
  NOINLINE static void M##_start(void) {                                                                 \
    BYTES uint8_t *to = (BYTES uint8_t *)M##_to, *from = (BYTES uint8_t *)&M##_from;                     \
    for (uint8_t k = 0; k < N + 2; k++) to[k] = 0xAA;                                                    \
    for (uint8_t k = 0; k < N; k++) from[k] = 17 * k + 3;                                                \
  }                                                                                                      \
  NOINLINE static void M##_show(void) {                                                                  \
    BYTES uint8_t *to = (BYTES uint8_t *)M##_to;                                                         \
    uint8_t hash = 0;                                                                                    \
    for (uint8_t k = 0; k < N + 2; k++) hash = (uint8_t)(hash << 1 | hash >> 7) ^ to[k];                 \
    put(hash);                                                                                           \
    M##_start();                                                                                         \
  }
MEMORY(plain, ) MEMORY(data, SPACE_idata) MEMORY(idata, SPACE_idata) MEMORY(pdata, SPACE_pdata) MEMORY(xdata, SPACE_xdata)

#define PAIR(TO, FROM)                                                                                   \
  NOINLINE static void TO##_##FROM(SPACE_##TO S *to, const SPACE_##FROM S *from) { *to = *from; }        \
  NOINLINE static void TO##_##FROM##_volatile(volatile SPACE_##TO S *to, const SPACE_##FROM S *from) {   \
    *to = *from;                                                                                         \
  }                                                                                                      \
  NOINLINE static void TO##_##FROM##_some(SPACE_##TO void *to, const SPACE_##FROM void *from, uint16_t n) { \
    __builtin_memcpy(to, from, n);                                                                       \
  }                                                                                                      \
  NOINLINE static void TO##_##FROM##_show(uint8_t n) {                                                   \
    TO##_##FROM((SPACE_##TO S *)&TO##_to[1], &FROM##_from);                                              \
    TO##_show();                                                                                         \
    TO##_##FROM##_volatile((SPACE_##TO S *)&TO##_to[1], &FROM##_from);                                   \
    TO##_show();                                                                                         \
    TO##_##FROM##_some(&TO##_to[1], &FROM##_from, n);                                                    \
    TO##_show();                                                                                         \
  }
#define TO_ALL(DO, FROM) DO(plain, FROM) DO(data, FROM) DO(idata, FROM) DO(pdata, FROM) DO(xdata, FROM)
#define ALL(DO) \
  TO_ALL(DO, plain) TO_ALL(DO, data) TO_ALL(DO, idata) TO_ALL(DO, pdata) TO_ALL(DO, xdata) TO_ALL(DO, code)
ALL(PAIR)

void run_tests(void) {
  static uint8_t calls;
  uint8_t n = calls++ ? 5 : 0;
  P2 = (uint16_t)page >> 8;
  plain_start(); data_start(); idata_start(); pdata_start(); xdata_start();
#define SHOW(TO, FROM) TO##_##FROM##_show(n);
  ALL(SHOW)
}
