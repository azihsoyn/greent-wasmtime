#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
extern void orig(void*, void*, void*, void*, uint64_t) __asm__("_orig");
extern void re26(void*, void*, void*, void*, uint64_t) __asm__("_re26");
extern void re28(void*, void*, void*, void*, uint64_t) __asm__("_re28");
extern void llvm(void*, void*, uint64_t) __asm__("_llvm");
static uint64_t ctx[64], store[8], m1[64];
static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1e9 + t.tv_nsec; }
static void call(int k, void *mem) {
    ctx[7] = (uint64_t)mem;
    if (k == 0) orig(0, 0, ctx, 0, 0);
    if (k == 1) re26(0, 0, ctx, 0, 0);
    if (k == 2) re28(0, 0, ctx, 0, 0);
    if (k == 3) llvm(ctx, ctx, 0);
}
static int cmp(const void *a, const void *b) { double x = *(double *)a, y = *(double *)b; return x < y ? -1 : x > y; }
int main(void) {
    static uint64_t a[4][8192];
    ctx[1] = (uint64_t)store;
    for (int k = 0; k < 4; k++) {
        for (int i = 0; i < 25; i++) a[k][i] = 0x9e3779b97f4a7c15ull * (i + 1);
        for (int i = 0; i < 100; i++) call(k, a[k]);
        if (memcmp(a[0], a[k], sizeof a[0])) { printf("form %d differs\n", k); return 1; }
    }
    static double t[4][400];
    for (int r = 0; r < 400; r++)
        for (int j = 0; j < 4; j++) {
            int k = (j + r) % 4;
            double s = now();
            for (int i = 0; i < 2000; i++) call(k, a[k]);
            t[k][r] = (now() - s) / 2000;
        }
    const char *n[] = {"orig", "re26", "re28", "llvm"};
    for (int k = 0; k < 4; k++) qsort(t[k], 400, sizeof(double), cmp);
    for (int k = 0; k < 4; k++) printf("%s %.1f ns %+.2f%%  ", n[k], t[k][40], (t[k][40] / t[0][40] - 1) * 100);
    puts("");
}
