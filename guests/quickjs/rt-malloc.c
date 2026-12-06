/* A dlmalloc mspace for each worker's JS runtime (quickjs-libc.c, with
   QJS_RT_MALLOC). wasi-libc's malloc has one lock for all threads, and a
   thousand workers starting at once wait on it. A runtime allocates and frees
   only on its own thread, so its mspace has no lock; it takes memory from
   malloc in segments (one lock per segment) and gives them back when the
   worker ends. */
#include <stddef.h>
#include <stdlib.h>

void *qjs_rt_segment_alloc(size_t size);

/* only mspaces are used (wasi-libc's additions need its global heap, so it
   is compiled too, unused) */
#define LACKS_SYS_MMAN_H 1
#define MSPACES 1
#define USE_LOCKS 0
#define HAVE_MORECORE 0
#define HAVE_MMAP 1
/* segments come from malloc; dlmalloc wants MFAIL ((void *)-1) on failure */
#define MMAP(s) qjs_rt_segment_alloc(s)
#define DIRECT_MMAP(s) qjs_rt_segment_alloc(s)
#define MUNMAP(a, s) (free(a), 0)
#define malloc_getpagesize ((size_t)4096)
#define DEFAULT_GRANULARITY ((size_t)8 * 1024)
#define MALLOC_ALIGNMENT 16
/* segments are many and small: do not walk them to find free ones (they
   are given back when the worker ends) */
#define NO_SEGMENT_TRAVERSAL 1
#define MAX_RELEASE_CHECK_RATE ((size_t)-1)
#define ABORT __builtin_unreachable()
#define LACKS_TIME_H 1
#define NO_MALLINFO 1
#define NO_MALLOC_STATS 1
#define USE_DL_PREFIX 1
#define DLMALLOC_EXPORT static
#include "malloc.c"

void *qjs_rt_segment_alloc(size_t size)
{
    /* dlmalloc aligns chunks itself: no need for page alignment, whose
       padding would be wasted in malloc */
    void *p = malloc(size);
    return p ? p : (void *)-1;
}

/* mspaces of workers that ended, kept for the next ones: giving their
   segments back to malloc scattered them among other blocks, and starting
   and ending many workers grew memory */
#include <pthread.h>
static pthread_mutex_t pool_lock = PTHREAD_MUTEX_INITIALIZER;
static void **pool;
static size_t pool_len, pool_size;

void *qjs_rt_mspace_new(void)
{
    void *ms = NULL;
    pthread_mutex_lock(&pool_lock);
    if (pool_len > 0)
        ms = pool[--pool_len];
    pthread_mutex_unlock(&pool_lock);
    return ms ? ms : create_mspace(0, 0);
}

/* The runtime has freed everything in it */
void qjs_rt_mspace_destroy(void *ms)
{
    pthread_mutex_lock(&pool_lock);
    if (pool_len == pool_size) {
        size_t size = pool_size ? pool_size * 2 : 64;
        void **p = realloc(pool, size * sizeof(*p));
        if (!p) {
            pthread_mutex_unlock(&pool_lock);
            destroy_mspace(ms);
            return;
        }
        pool = p;
        pool_size = size;
    }
    pool[pool_len++] = ms;
    pthread_mutex_unlock(&pool_lock);
}

void *qjs_rt_calloc(void *ms, size_t count, size_t size)
{
    return mspace_calloc(ms, count, size);
}

void *qjs_rt_malloc(void *ms, size_t size)
{
    return mspace_malloc(ms, size);
}

void qjs_rt_free(void *ms, void *ptr)
{
    mspace_free(ms, ptr);
}

void *qjs_rt_realloc(void *ms, void *ptr, size_t size)
{
    if (!size) {
        mspace_free(ms, ptr);
        return NULL;
    }
    return mspace_realloc(ms, ptr, size);
}

size_t qjs_rt_usable_size(const void *ptr)
{
    return ptr ? mspace_usable_size(ptr) : 0;
}
