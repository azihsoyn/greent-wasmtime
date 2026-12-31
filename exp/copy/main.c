// The inner loop of a Mandelbrot program as greent compiles it, and with one thing changed at a time.
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#define N 20000000L
static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1e3 + t.tv_nsec / 1e6; }
#define HEAD "fmul d22, d0, d0\n fmul d23, d1, d1\n fadd d24, d22, d23\n fmov d25, #4.0\n fcmp d24, d25\n b.gt 9f\n add %w0, %w0, #1\n fsub d23, d22, d23\n"
#define TAIL "cmp %w1, %w0\n b.ne 1b\n 9:\n"
#define LOOP(name, first, body) \
  static __attribute__((noinline)) long name(double a, double b) { \
    long i = 0, n = N; \
    __asm__ volatile("movi d0, #0\n movi d23, #0\n movi d1, #0\n fmov d20, %d2\n fmov d21, %d3\n .p2align 6\n 1:\n" first HEAD body TAIL \
      : "+r"(i) : "r"(n), "w"(a), "w"(b) : "v0", "v1", "v20", "v21", "v22", "v23", "v24", "v25", "cc"); \
    return i; }
LOOP(copy, "mov v0.16b, v23.16b\n", "fadd d23, d20, d23\n fadd d24, d0, d0\n fmul d24, d24, d1\n fadd d1, d24, d21\n")
LOOP(fcopy, "fmov d0, d23\n", "fadd d23, d20, d23\n fadd d24, d0, d0\n fmul d24, d24, d1\n fadd d1, d24, d21\n")
LOOP(order, "", "fadd d24, d0, d0\n fadd d0, d20, d23\n fmul d24, d24, d1\n fadd d1, d24, d21\n")
int main(void) {
  long (*f[])(double, double) = {copy, fcopy, order};
  const char *name[] = {"mov v (now)", "fmov d", "other order, no copy"};
  double best[3] = {1e9, 1e9, 1e9};
  for (int r = 0; r < 15; r++)
    for (int v = 0; v < 3; v++) {
      double t = now();
      if (f[v](-0.1, 0.1) != N) { printf("left early\n"); return 1; }
      t = now() - t;
      if (t < best[v]) best[v] = t;
    }
  for (int v = 0; v < 3; v++) printf("%-22s %7.2f ms  %.3f\n", name[v], best[v], best[v] / best[0]);
}
