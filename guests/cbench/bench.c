// Thread benchmarks in plain C + pthreads, so the same source builds for
// wasm32-wasip1-threads (greent, wasmtime <= 46), wasm32-wasip3 cooperative
// threads (wasi-libc's experimental-coop-threads sysroot), and natively.
//
//   bench pingpong PAIRS ROUNDS   pairs hand a turn back and forth (mutex + condvar)
//   bench spawn N                 start N threads, each bumps a shared counter, join all
//   bench mandel W H ITER THREADS Mandelbrot rows shared through an atomic counter
//   bench idle N HOLD_MS [STACK_KB] start N threads that all block on one condvar,
//                                 print "ready", hold HOLD_MS, then release and join
//                                 (to measure memory per blocked thread)
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#define STACK_SIZE (64 * 1024)

static double now_ms(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return ts.tv_sec * 1e3 + ts.tv_nsec / 1e6;
}

static pthread_t start_sized(void *(*fn)(void *), void *arg, size_t stack) {
    pthread_attr_t attr;
    pthread_attr_init(&attr);
    pthread_attr_setstacksize(&attr, stack);
    pthread_t t;
    if (pthread_create(&t, &attr, fn, arg) != 0) {
        fprintf(stderr, "pthread_create failed\n");
        exit(1);
    }
    pthread_attr_destroy(&attr);
    return t;
}

static pthread_t start(void *(*fn)(void *), void *arg) {
    return start_sized(fn, arg, STACK_SIZE);
}

// ---- pingpong
struct pair {
    pthread_mutex_t m;
    pthread_cond_t c;
    int turn;
    long rounds;
};
struct side {
    struct pair *p;
    int me;
};

static void *pingpong_side(void *arg) {
    struct side *s = arg;
    struct pair *p = s->p;
    for (long i = 0; i < p->rounds; i++) {
        pthread_mutex_lock(&p->m);
        while (p->turn != s->me) pthread_cond_wait(&p->c, &p->m);
        p->turn = 1 - s->me;
        pthread_cond_signal(&p->c);
        pthread_mutex_unlock(&p->m);
    }
    return NULL;
}

static void pingpong(long pairs, long rounds) {
    struct pair *ps = calloc(pairs, sizeof *ps);
    struct side *sides = calloc(pairs * 2, sizeof *sides);
    pthread_t *ts = calloc(pairs * 2, sizeof *ts);
    double t0 = now_ms();
    for (long i = 0; i < pairs; i++) {
        pthread_mutex_init(&ps[i].m, NULL);
        pthread_cond_init(&ps[i].c, NULL);
        ps[i].rounds = rounds;
        for (int me = 0; me < 2; me++) {
            sides[i * 2 + me] = (struct side){&ps[i], me};
            ts[i * 2 + me] = start(pingpong_side, &sides[i * 2 + me]);
        }
    }
    for (long i = 0; i < pairs * 2; i++) pthread_join(ts[i], NULL);
    printf("pingpong %ld %ld elapsed=%.3fms\n", pairs, rounds, now_ms() - t0);
}

// ---- spawn
static pthread_mutex_t counter_m = PTHREAD_MUTEX_INITIALIZER;
static long counter;

static void *bump(void *arg) {
    (void)arg;
    pthread_mutex_lock(&counter_m);
    counter++;
    pthread_mutex_unlock(&counter_m);
    return NULL;
}

static void spawn(long n) {
    pthread_t *ts = calloc(n, sizeof *ts);
    double t0 = now_ms();
    for (long i = 0; i < n; i++) ts[i] = start(bump, NULL);
    for (long i = 0; i < n; i++) pthread_join(ts[i], NULL);
    double dt = now_ms() - t0;
    if (counter != n) {
        fprintf(stderr, "counter %ld != %ld\n", counter, n);
        exit(1);
    }
    printf("spawn %ld elapsed=%.3fms\n", n, dt);
}

// ---- mandel
static long mw, mh, miter;
static unsigned char *img;
static long next_row;

static void *mandel_worker(void *arg) {
    (void)arg;
    for (;;) {
        long row = __atomic_fetch_add(&next_row, 1, __ATOMIC_RELAXED);
        if (row >= mh) return NULL;
        double cy = -1.2 + 2.4 * row / mh;
        for (long col = 0; col < mw; col++) {
            double cx = -2.2 + 3.0 * col / mw, x = 0, y = 0;
            long i = 0;
            for (; i < miter; i++) {
                double x2 = x * x, y2 = y * y;
                if (x2 + y2 > 4.0) break;
                y = 2 * x * y + cy;
                x = x2 - y2 + cx;
            }
            img[row * mw + col] = i == miter ? 255 : (unsigned char)(255 * i / miter);
        }
    }
}

static void mandel(long w, long h, long iter, long threads) {
    mw = w, mh = h, miter = iter;
    img = calloc(w * h, 1);
    pthread_t *ts = calloc(threads, sizeof *ts);
    double t0 = now_ms();
    for (long i = 0; i < threads; i++) ts[i] = start(mandel_worker, NULL);
    for (long i = 0; i < threads; i++) pthread_join(ts[i], NULL);
    double dt = now_ms() - t0;
    uint64_t hsh = 0xcbf29ce484222325ull;
    for (long i = 0; i < w * h; i++) hsh = (hsh ^ img[i]) * 0x100000001b3ull;
    printf("mandel %ldx%ld iter=%ld threads=%ld elapsed=%.3fms fnv1a=%016llx\n", w, h, iter, threads, dt,
           (unsigned long long)hsh);
}

// ---- idle
static pthread_mutex_t idle_m = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t idle_c = PTHREAD_COND_INITIALIZER;
static int idle_go;
static long idle_waiting;

static void *idle_thread(void *arg) {
    (void)arg;
    pthread_mutex_lock(&idle_m);
    idle_waiting++;
    while (!idle_go) pthread_cond_wait(&idle_c, &idle_m);
    pthread_mutex_unlock(&idle_m);
    return NULL;
}

static void idle(long n, long hold_ms, long stack_kb) {
    pthread_t *t = malloc(sizeof(pthread_t) * n);
    for (long i = 0; i < n; i++) t[i] = start_sized(idle_thread, NULL, (size_t)stack_kb * 1024);
    for (;;) {
        pthread_mutex_lock(&idle_m);
        long w = idle_waiting;
        pthread_mutex_unlock(&idle_m);
        if (w == n) break;
        struct timespec ts = {0, 1000000};
        nanosleep(&ts, NULL);
    }
    printf("idle %ld ready\n", n);
    fflush(stdout);
    struct timespec hold = {hold_ms / 1000, (hold_ms % 1000) * 1000000};
    nanosleep(&hold, NULL);
    pthread_mutex_lock(&idle_m);
    idle_go = 1;
    pthread_cond_broadcast(&idle_c);
    pthread_mutex_unlock(&idle_m);
    for (long i = 0; i < n; i++) pthread_join(t[i], NULL);
    free(t);
    printf("idle %ld done\n", n);
}

int main(int argc, char **argv) {
    if (argc >= 4 && !strcmp(argv[1], "pingpong")) pingpong(atol(argv[2]), atol(argv[3]));
    else if (argc >= 3 && !strcmp(argv[1], "spawn")) spawn(atol(argv[2]));
    else if (argc >= 6 && !strcmp(argv[1], "mandel")) mandel(atol(argv[2]), atol(argv[3]), atol(argv[4]), atol(argv[5]));
    else if (argc >= 4 && !strcmp(argv[1], "idle")) idle(atol(argv[2]), atol(argv[3]), argc >= 5 ? atol(argv[4]) : STACK_SIZE / 1024);
    else {
        fprintf(stderr, "usage: bench pingpong PAIRS ROUNDS | spawn N | mandel W H ITER THREADS\n");
        return 2;
    }
    return 0;
}
