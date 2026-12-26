// RUN: -g => 0d 0d
// RUN: -gdwarf-4 -ffunction-sections => 0d 0d
#include "io.h"
struct node { uint8_t value, weight; };
static NOINLINE uint16_t weigh(const struct node *n, uint8_t count) {
  uint16_t total = 0;
  for (uint8_t i = 0; i < count; i++) {
    uint16_t part = n[i].value * n[i].weight;
    total += part;
  }
  return total;
}
static struct node nodes[2];
void run_tests(void) {
  nodes[0].value = 3; nodes[0].weight = 1;
  nodes[1].value = 5; nodes[1].weight = 2;
  put(weigh(nodes, 2));
}
