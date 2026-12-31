#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#define FORMS(X) X(orig) X(llvm) X(re26) X(h12) X(h40) X(h200) X(re28) X(l26) X(l26h40) X(l28)
typedef void F(void *, void *, uint64_t, void *, uint64_t);
#define DECL(n) extern F n __asm__("_" #n);
FORMS(DECL)
#define PTR(n) n,
#define STR(n) #n,
static F *const fn[] = {FORMS(PTR)};
static const char *const name[] = {FORMS(STR)};
enum { N = sizeof fn / sizeof *fn, R = 300 };
static uint64_t ctx[64], store[8], a[N][8192];
static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1e9 + t.tv_nsec; }
/* LLVM's form takes (vmctx, caller, address), Cranelift's vmctx in x2 and the address in x4. */
static void call(int k, void *mem) {
    ctx[7] = (uint64_t)mem;
    if (name[k][0] == 'l') fn[k](ctx, ctx, 0, 0, 0);
    else fn[k](0, 0, (uint64_t)ctx, 0, 0);
}
static int cmp(const void *a, const void *b) { double x = *(double *)a, y = *(double *)b; return x < y ? -1 : x > y; }
int main(void) {
    ctx[1] = (uint64_t)store;
    for (int k = 0; k < N; k++) {
        for (int i = 0; i < 25; i++) a[k][i] = 0x9e3779b97f4a7c15ull * (i + 1);
        for (int i = 0; i < 100; i++) call(k, a[k]);
        if (memcmp(a[0], a[k], sizeof a[0])) { printf("%s differs\n", name[k]); return 1; }
    }
    static double t[N][R];
    for (int r = 0; r < R; r++)
        for (int j = 0; j < N; j++) {
            int k = (j + r) % N;
            double s = now();
            for (int i = 0; i < 1000; i++) call(k, a[k]);
            t[k][r] = (now() - s) / 1000;
        }
    for (int k = 0; k < N; k++) qsort(t[k], R, sizeof(double), cmp);
    printf("ROW");
    for (int k = 0; k < N; k++) printf(" %s=%.2f", name[k], t[k][R / 10]);
    puts("");
}
