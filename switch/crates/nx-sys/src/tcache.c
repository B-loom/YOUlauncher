/* The heap of Rust's blocks of up to 32 KiB (YOUlauncher Horizon on the Nintendo Switch): blocks
 * of 40 size classes carved from one region taken from newlib at the first allocation, a free list
 * per class and per thread, and a shared one per class that the threads give their extra blocks
 * to and take them back from, in batches.
 *
 * newlib's malloc has one lock, and a contended libnx mutex goes straight to the kernel
 * (svcArbitrateLock); its bins also get slow once a heap of a gigabyte is fragmented. On the
 * console (build33, 08/12/2026, 20 s sampled 100 times a second) the integrated server's thread,
 * ticking the mobs, spent 39 % of its samples inside _malloc_r, 30 % inside _free_r and 27 % waiting
 * for their lock; the chunk loading workers waited for it 91 % of the time. On a PC the engine uses
 * mimalloc, a heap per thread. The engine's heap on the Switch
 * (engine/crates/horizon-threads/src/switch_heap.rs, under the game's global allocator) calls
 * nx_rust_malloc, nx_rust_calloc, nx_rust_realloc and nx_rust_free.
 *
 * Bigger blocks, blocks aligned past 16 bytes and every C allocation (Mesa, libnx, newlib) stay
 * newlib's. With a cache in front of every malloc (-Wl,--wrap=malloc), Ryujinx stopped on entering
 * a world: Mesa's command buffer asked the GPU to write a semaphore at 0xFFFFFFFFFFFFFFFF. malloc
 * is not wrapped. free, realloc and malloc_usable_size are (build.rs lists them), so a block of the
 * region that reaches C is still handled: an address inside the region is one of its blocks,
 * anything else goes to newlib.
 *
 * The region is never given back: its blocks only change hands between the threads and the shared
 * lists. A thread keeps at most `limit` blocks per class (64 KiB of them, 8 to 256 blocks) and gives
 * half back past that. If the region is full, Rust's blocks come from newlib again.
 *
 * Compiled by devkitA64's gcc, whose __thread works on the Switch (-mtp=soft reads libnx's thread
 * pointer); Rust's thread_local! there goes through pthread keys. A pthread key set from inside an
 * allocation (for the flush at thread exit) would enter src/switch.rs's key table while that table
 * allocates itself: the thread-exit destructor of that key table calls nx_tcache_thread_exit
 * instead. A thread that never sets a Rust thread-local has no such table and keeps its blocks when
 * it ends (at most `limit` per class).
 *
 * NX_HEAP_TEST builds it for a PC, with pthreads and the C library's heap, for
 * switch/tools/heap_test.c. */
#include <malloc.h>
#include <stdatomic.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#ifdef NX_HEAP_TEST
#include <pthread.h>
typedef pthread_mutex_t lock_t;
#define LOCK_INIT PTHREAD_MUTEX_INITIALIZER
static void lock(lock_t *l) { pthread_mutex_lock(l); }
static void unlock(lock_t *l) { pthread_mutex_unlock(l); }
#define real_free free
#define real_realloc realloc
static void *region_alloc(size_t align, size_t size) { return __mingw_aligned_malloc(size, align); }
static void region_free(void *p) { __mingw_aligned_free(p); }
#else
/* libnx's Mutex (kernel/mutex.h): a u32 the kernel arbitrates once contended. */
typedef uint32_t lock_t;
#define LOCK_INIT 0
bool mutexTryLock(lock_t *m);
void mutexLock(lock_t *m);
void mutexUnlock(lock_t *m);
void __real_free(void *p);
void *__real_realloc(void *p, size_t n);
size_t __real_malloc_usable_size(void *p);
#define real_free __real_free
#define real_realloc __real_realloc
/* A shared list is held for a few dozen instructions: retry before asking the kernel. */
static void lock(lock_t *l) {
    for (int i = 0; i < 64; i++) {
        if (mutexTryLock(l)) return;
        __asm__ volatile("yield");
    }
    mutexLock(l);
}
static void unlock(lock_t *l) { mutexUnlock(l); }
static void *region_alloc(size_t align, size_t size) { return memalign(align, size); }
static void region_free(void *p) { __real_free(p); }
#endif

/* Classes: 16 to 128 bytes by 16, then four per doubling up to 32 KiB. All multiples of 16, carved
 * from spans aligned to 64 KiB: every block is aligned to 16 bytes, as newlib's are. */
#define CLASSES 40
#define MAX_SMALL 32768
#define PAGE_SHIFT 16
#define PAGE ((size_t)1 << PAGE_SHIFT)

static uint32_t class_size[CLASSES];
static uint32_t span_size[CLASSES];
static uint32_t limit[CLASSES];

static inline unsigned size_class(size_t size) {
    if (size <= 128) return size <= 16 ? 0 : (unsigned)((size + 15) >> 4) - 1;
    size_t s = size - 1;
    unsigned b = 63 - (unsigned)__builtin_clzll(s);
    return 8 + (b - 7) * 4 + (unsigned)((s >> (b - 2)) & 3);
}

/* The region: [region_base, region_end), spans handed out from region_next up. page_class holds
 * each 64 KiB page's class + 1 (0: no span there yet). */
static uintptr_t region_base, region_end;
static _Atomic uintptr_t region_next;
static uint8_t *page_class;
/* 0: not made yet, 1: ready, 2: newlib refused every size (Rust's blocks stay newlib's). */
static atomic_int ready;
static lock_t init_lock = LOCK_INIT;

/* Sizes tried for the region, the first newlib gives: the game held about 1 GiB in all at its
 * peak on the console, of the 3.1 GiB an application has. */
static const size_t region_sizes[] = {(size_t)1536 << 20, (size_t)1024 << 20, (size_t)768 << 20,
                                      (size_t)512 << 20, (size_t)256 << 20};

static void heap_init(void) {
    lock(&init_lock);
    if (atomic_load_explicit(&ready, memory_order_relaxed) == 0) {
        for (unsigned k = 0; k < CLASSES; k++) {
            if (k < 8) {
                class_size[k] = 16 * (k + 1);
            } else {
                unsigned b = 7 + (k - 8) / 4, q = (k - 8) % 4;
                class_size[k] = (1u << b) + (q + 1) * (1u << (b - 2));
            }
            size_t span = class_size[k] <= 8192 ? PAGE : ((size_t)class_size[k] * 8 + PAGE - 1) & ~(PAGE - 1);
            span_size[k] = (uint32_t)span;
            uint32_t n = 65536 / class_size[k];
            limit[k] = n < 8 ? 8 : n > 256 ? 256 : n;
        }
        int state = 2;
        for (size_t i = 0; i < sizeof region_sizes / sizeof *region_sizes; i++) {
            size_t size = region_sizes[i];
            void *region = region_alloc(PAGE, size);
            if (!region) continue;
            page_class = calloc(size >> PAGE_SHIFT, 1);
            if (!page_class) {
                region_free(region);
                continue;
            }
            region_base = (uintptr_t)region;
            region_end = region_base + size;
            atomic_store_explicit(&region_next, region_base, memory_order_relaxed);
            state = 1;
            break;
        }
        atomic_store_explicit(&ready, state, memory_order_release);
    }
    unlock(&init_lock);
}

/* Only a block of the region is inside it, and no block is before the region is ready. */
static inline bool in_region(const void *p) {
    if (atomic_load_explicit(&ready, memory_order_acquire) != 1) return false;
    return (uintptr_t)p - region_base < region_end - region_base;
}

static inline unsigned class_of(const void *p) {
    return page_class[((uintptr_t)p - region_base) >> PAGE_SHIFT] - 1u;
}

/* A new span for class k; NULL once the region is full. */
static char *new_span(unsigned k) {
    size_t size = span_size[k];
    uintptr_t start = atomic_fetch_add_explicit(&region_next, size, memory_order_relaxed);
    if (start >= region_end || region_end - start < size) return NULL;
    memset(page_class + ((start - region_base) >> PAGE_SHIFT), (int)(k + 1), size >> PAGE_SHIFT);
    return (char *)start;
}

enum { UNSET, ACTIVE, DONE };

struct cache {
    void *head[CLASSES];
    uint32_t count[CLASSES];
    /* The span being carved, per class: the next block and the span's end. */
    char *next[CLASSES];
    char *end[CLASSES];
    int state;
};

/* A TLS common symbol: libnx's linker script places .tcommon after every other thread-local, so
 * the cache leaves the others where they were. Ryujinx reads the 8 bytes at libnx's thread
 * pointer + 0x1A8 as a pointer to the thread's name (where Nintendo's SDK keeps it); placed
 * first, a cache pushed libnx's path buffer (__nx_dev_path_buf) there, the last path's bytes
 * became that pointer, and Ryujinx recursed in its invalid-access handler until its stack
 * overflowed. Where the others are, these 8 bytes stay zero (inside the path buffer, past
 * 360 characters). */
__thread struct cache nx_tcache __attribute__((common));
#define tcache nx_tcache

/* The blocks the threads gave back, per class. */
struct shared {
    lock_t lock;
    void *head;
    uint32_t count;
};
static struct shared shared[CLASSES];
#ifdef NX_HEAP_TEST
static void shared_init(void) {
    for (unsigned k = 0; k < CLASSES; k++) pthread_mutex_init(&shared[k].lock, NULL);
}
#endif

static void shared_push(unsigned k, void *first, void *last, uint32_t n) {
    struct shared *s = &shared[k];
    lock(&s->lock);
    *(void **)last = s->head;
    s->head = first;
    __atomic_store_n(&s->count, s->count + n, __ATOMIC_RELAXED);
    unlock(&s->lock);
}

/* Gives the first n blocks of the thread's class k to the shared list. */
static void give_back(struct cache *c, unsigned k, uint32_t n) {
    void *first = c->head[k], *last = first;
    for (uint32_t i = 1; i < n; i++) last = *(void **)last;
    c->head[k] = *(void **)last;
    c->count[k] -= n;
    shared_push(k, first, last, n);
}

static void *take(struct cache *c, unsigned k) {
    void *p = c->head[k];
    if (p) {
        c->head[k] = *(void **)p;
        c->count[k]--;
        return p;
    }
    struct shared *s = &shared[k];
    if (__atomic_load_n(&s->count, __ATOMIC_RELAXED)) {
        uint32_t want = limit[k] / 2, n = 0;
        lock(&s->lock);
        while (s->head && n < want) {
            void *q = s->head;
            s->head = *(void **)q;
            *(void **)q = c->head[k];
            c->head[k] = q;
            n++;
        }
        __atomic_store_n(&s->count, s->count - n, __ATOMIC_RELAXED);
        unlock(&s->lock);
        c->count[k] += n;
        if ((p = c->head[k])) {
            c->head[k] = *(void **)p;
            c->count[k]--;
            return p;
        }
    }
    if (!c->next[k] || (size_t)(c->end[k] - c->next[k]) < class_size[k]) {
        char *span = new_span(k);
        if (!span) return NULL;
        c->next[k] = span;
        c->end[k] = span + span_size[k];
    }
    p = c->next[k];
    c->next[k] += class_size[k];
    return p;
}

static void release(void *p) {
    unsigned k = class_of(p);
    struct cache *c = &tcache;
    if (c->state == UNSET) c->state = ACTIVE;
    if (c->state == ACTIVE) {
        *(void **)p = c->head[k];
        c->head[k] = p;
        if (++c->count[k] > limit[k]) give_back(c, k, limit[k] / 2);
        return;
    }
    shared_push(k, p, p, 1);
}

/* The thread is ending: its blocks go to the shared lists, and its later allocations (the rest
 * of its teardown) to newlib. */
void nx_tcache_thread_exit(void) {
    struct cache *c = &tcache;
    if (c->state == ACTIVE) {
        for (unsigned k = 0; k < CLASSES; k++) {
            if (c->count[k]) give_back(c, k, c->count[k]);
        }
    }
    c->state = DONE;
}

void *nx_rust_malloc(size_t size) {
    if (size <= MAX_SMALL) {
        int state = atomic_load_explicit(&ready, memory_order_acquire);
        if (state == 0) {
#ifdef NX_HEAP_TEST
            static pthread_once_t once = PTHREAD_ONCE_INIT;
            pthread_once(&once, shared_init);
#endif
            heap_init();
            state = atomic_load_explicit(&ready, memory_order_acquire);
        }
        struct cache *c = &tcache;
        if (c->state == UNSET) c->state = ACTIVE;
        if (state == 1 && c->state == ACTIVE) {
            void *p = take(c, size_class(size));
            if (p) return p;
        }
    }
    return malloc(size);
}

void *nx_rust_calloc(size_t size) {
    void *p = nx_rust_malloc(size);
    if (p) memset(p, 0, size);
    return p;
}

void nx_rust_free(void *p) {
    if (!p) return;
    if (in_region(p)) {
        release(p);
    } else {
        real_free(p);
    }
}

/* A block of the region resized: in place while the new size fits its class and uses at least a
 * quarter of it. `old`: the bytes to keep. */
static void *resize(void *p, size_t old, size_t size) {
    size_t have = class_size[class_of(p)];
    if (size <= have && size >= have / 4) return p;
    void *q = nx_rust_malloc(size);
    if (!q) return NULL;
    memcpy(q, p, old < size ? old : size);
    release(p);
    return q;
}

void *nx_rust_realloc(void *p, size_t old, size_t size) {
    if (in_region(p)) return resize(p, old, size);
    return real_realloc(p, size);
}

/* C's view of the region's blocks (-Wl,--wrap). */
#ifndef NX_HEAP_TEST
void __wrap_free(void *p) {
    if (in_region(p)) {
        release(p);
    } else {
        __real_free(p);
    }
}

void *__wrap_realloc(void *p, size_t size) {
    if (p && in_region(p)) return resize(p, class_size[class_of(p)], size);
    return __real_realloc(p, size);
}

size_t __wrap_malloc_usable_size(void *p) {
    if (in_region(p)) return class_size[class_of(p)];
    return __real_malloc_usable_size(p);
}
#endif

/* For the memory log: the region's size and the bytes of it handed out as spans so far. */
void nx_heap_stats(size_t *region, size_t *carved) {
    if (atomic_load_explicit(&ready, memory_order_acquire) != 1) {
        *region = *carved = 0;
        return;
    }
    uintptr_t next = atomic_load_explicit(&region_next, memory_order_relaxed);
    *region = region_end - region_base;
    *carved = (next < region_end ? next : region_end) - region_base;
}
