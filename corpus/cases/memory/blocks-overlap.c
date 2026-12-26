/* Blocks of bytes that overlap, that are set to one value, and that have more than 255 bytes, behind pointers that name
   their memory. */
// RUN: => c1 46 c1 46 c1 46 c1 46 c1 46 c1 46 c1 46 c1 46 c1 46 5a 5a aa 42 41 42 aa aa 44 aa 04 4a 04 4a 04 4a 04 4a 04 4a 04 4a 04 4a 04 4a 04 4a 5a 5a aa 42 41 42 45 46 48 aa
#include "io.h"
#define SPACE_plain
#define SPACE_data __attribute__((address_space(1)))
#define SPACE_idata __attribute__((address_space(2)))
#define SPACE_pdata __attribute__((address_space(3)))
#define SPACE_xdata __attribute__((address_space(4)))
#define SPACE_code __attribute__((address_space(5)))
#define P2 (*(volatile __attribute__((address_space(7))) uint8_t *)0xA0)  /* the upper half of an address in PDATA */
#define N 13

static uint8_t plain[N];
static SPACE_data uint8_t data[N];
static SPACE_idata uint8_t idata[N];
static SPACE_xdata uint8_t xdata[N];
static SPACE_xdata uint8_t page[256] __attribute__((aligned(256)));
#define PAGE(AT) ((SPACE_pdata uint8_t *)(AT))

/* TO and FROM are two names for one memory. */
#define MOVE(NAME, TO, FROM)                                                                             \
  NOINLINE static void NAME(SPACE_##TO uint8_t *to, SPACE_##FROM uint8_t *from, uint8_t n) {             \
    __builtin_memmove(to, from, n);                                                                      \
  }                                                                                                      \
  NOINLINE static void NAME##_fixed(SPACE_##TO uint8_t *to, SPACE_##FROM uint8_t *from) {                \
    __builtin_memmove(to, from, 7);                                                                      \
  }
MOVE(plain_plain, plain, plain) MOVE(data_data, data, data) MOVE(data_idata, data, idata) MOVE(idata_data, idata, data)
MOVE(idata_idata, idata, idata) MOVE(xdata_xdata, xdata, xdata) MOVE(xdata_plain, xdata, plain)
MOVE(plain_idata, plain, idata) MOVE(pdata_pdata, pdata, pdata)

#define SET(M)                                                                                           \
  NOINLINE static void M##_set(SPACE_##M uint8_t *to, uint8_t v, uint8_t n) { __builtin_memset(to, v, n); } \
  NOINLINE static void M##_clear(SPACE_##M uint8_t *to) { __builtin_memset(to, 0, 7); }
SET(plain) SET(data) SET(idata) SET(pdata) SET(xdata)

/* BYTES is the memory of M for a pointer that is only known at run time. */
#define SHOW(NAME, M, FROM, BYTES)                                                                       \
  NOINLINE static void NAME##_show(BYTES uint8_t *all, uint8_t n) {                                      \
    uint8_t hash = 0;                                                                                    \
    for (uint8_t k = 0; k < N; k++) all[k] = 17 * k + 3;                                                 \
    NAME((SPACE_##M uint8_t *)all + 2, (SPACE_##FROM uint8_t *)all, n);                                  \
    NAME##_fixed((SPACE_##M uint8_t *)all, (SPACE_##FROM uint8_t *)all + 3);                             \
    NAME##_fixed((SPACE_##M uint8_t *)all + 5, (SPACE_##FROM uint8_t *)all + 4);                         \
    for (uint8_t k = 0; k < N; k++) hash = (uint8_t)(hash << 1 | hash >> 7) ^ all[k];                    \
    put(hash);                                                                                           \
    M##_set((SPACE_##M uint8_t *)all + 6, n, n);                                                         \
    M##_clear((SPACE_##M uint8_t *)all + 1);                                                             \
    for (uint8_t k = 0; k < N; k++) hash = (uint8_t)(hash << 1 | hash >> 7) ^ all[k];                    \
    put(hash);                                                                                           \
  }
SHOW(plain_plain, plain, plain, SPACE_plain) SHOW(data_data, data, data, SPACE_idata)
SHOW(data_idata, data, idata, SPACE_idata) SHOW(idata_data, idata, data, SPACE_idata)
SHOW(idata_idata, idata, idata, SPACE_idata) SHOW(xdata_xdata, xdata, xdata, SPACE_xdata)
SHOW(xdata_plain, xdata, plain, SPACE_xdata) SHOW(plain_idata, plain, idata, SPACE_idata)
SHOW(pdata_pdata, pdata, pdata, SPACE_pdata)

#define TEN "ABCDEFGHIJ"
#define SIXTY TEN TEN TEN TEN TEN TEN
static const SPACE_code uint8_t text[300] = SIXTY SIXTY SIXTY SIXTY SIXTY;
static SPACE_xdata uint8_t copy[302];
NOINLINE static void show(uint16_t at) { put(copy[at]); }
NOINLINE static void large(uint16_t n) {
  __builtin_memset(copy, 0xAA, sizeof copy);
  __builtin_memcpy(copy + 1, text, n);
  __builtin_memmove(copy + 3, copy + 1, n - 2);
  show(0); show(2); show(3); show(4); show(257); show(258); show(n); show(n + 1);
}

void run_tests(void) {
  static uint8_t calls;
  uint8_t n = calls ? 6 : 0;
  P2 = (uint16_t)page >> 8;
  plain_plain_show(plain, n);
  data_data_show((SPACE_idata uint8_t *)data, n);
  data_idata_show((SPACE_idata uint8_t *)data, n);
  idata_data_show((SPACE_idata uint8_t *)data, n);
  idata_idata_show(idata, n);
  xdata_xdata_show(xdata, n);
  xdata_plain_show(xdata, n);
  plain_idata_show(idata, n);
  pdata_pdata_show(PAGE(0x40), n);
  __builtin_memset(PAGE(0), 0x5A, 256);
  put(page[0]); put(page[255]);
  large(calls++ ? 300 : 256);
}
