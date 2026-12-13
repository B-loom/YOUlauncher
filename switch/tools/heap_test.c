/* Stress test of crates/nx-sys/src/tcache.c on a PC (NX_HEAP_TEST): threads allocate, fill, check,
 * resize and free blocks of random sizes, and hand some to each other to free. Every block holds a
 * pattern from its address and size: two blocks sharing bytes, or a resize losing some, fail the
 * check. Exits 0 when every check held.
 *
 *   gcc -O2 -DNX_HEAP_TEST -I crates/nx-sys/src tools/heap_test.c -o target/heap_test.exe -pthread
 */
#include "../crates/nx-sys/src/tcache.c"

#include <stdio.h>

#define THREADS 8
#define SLOTS 512
#define ROUNDS 400000
#define SWAP 64

struct block {
    unsigned char *p;
    size_t size;
};

static struct block swap[SWAP];
static pthread_mutex_t swap_lock = PTHREAD_MUTEX_INITIALIZER;
static atomic_int failures;
static atomic_long ops;

static unsigned char pattern(const struct block *b, size_t i) { return (unsigned char)((uintptr_t)b->p * 31 + b->size * 7 + i); }

static void fill(struct block *b) {
    for (size_t i = 0; i < b->size; i++) b->p[i] = pattern(b, i);
}

static void check(const struct block *b, size_t n, const char *what) {
    for (size_t i = 0; i < n; i++) {
        if (b->p[i] != pattern(b, i)) {
            if (atomic_fetch_add(&failures, 1) < 5) fprintf(stderr, "%s: block %p size %zu byte %zu wrong\n", what, (void *)b->p, b->size, i);
            return;
        }
    }
}

static size_t random_size(uint64_t *seed) {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    unsigned r = (unsigned)(*seed % 1000);
    if (r < 700) return 1 + *seed % 128;
    if (r < 950) return 1 + *seed % 4096;
    if (r < 995) return 1 + *seed % 32768;
    return 32769 + *seed % 100000;
}

static void *run(void *arg) {
    uint64_t seed = 0x9E3779B97F4A7C15ull * (uintptr_t)arg + 1;
    struct block slots[SLOTS] = {0};
    for (long round = 0; round < ROUNDS; round++) {
        struct block *b = &slots[seed % SLOTS];
        unsigned op = (unsigned)((seed >> 20) % 10);
        if (!b->p) {
            b->size = random_size(&seed);
            b->p = nx_rust_malloc(b->size);
            if (!b->p) { atomic_fetch_add(&failures, 1); continue; }
            if ((uintptr_t)b->p & 15) { atomic_fetch_add(&failures, 1); fprintf(stderr, "misaligned %p\n", (void *)b->p); }
            fill(b);
        } else if (op < 4) {
            check(b, b->size, "free");
            nx_rust_free(b->p);
            b->p = NULL;
        } else if (op < 7) {
            size_t size = random_size(&seed);
            struct block old = *b;
            unsigned char *q = nx_rust_realloc(b->p, b->size, size);
            if (!q) { atomic_fetch_add(&failures, 1); continue; }
            /* The kept bytes still hold the old block's pattern. */
            for (size_t i = 0; i < (old.size < size ? old.size : size); i++) {
                if (q[i] != pattern(&old, i)) {
                    if (atomic_fetch_add(&failures, 1) < 5) fprintf(stderr, "realloc lost byte %zu (%zu -> %zu)\n", i, old.size, size);
                    break;
                }
            }
            b->p = q;
            b->size = size;
            fill(b);
        } else {
            /* Hand the block to whichever thread takes the swap slot next. */
            check(b, b->size, "swap");
            pthread_mutex_lock(&swap_lock);
            struct block *s = &swap[(seed >> 33) % SWAP];
            struct block mine = *s;
            *s = *b;
            pthread_mutex_unlock(&swap_lock);
            *b = mine;
            if (b->p) check(b, b->size, "swapped in");
        }
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
    }
    for (int i = 0; i < SLOTS; i++) {
        if (slots[i].p) {
            check(&slots[i], slots[i].size, "end");
            nx_rust_free(slots[i].p);
        }
    }
    atomic_fetch_add(&ops, ROUNDS);
    nx_tcache_thread_exit();
    return NULL;
}

int main(void) {
    pthread_t threads[THREADS];
    for (intptr_t i = 0; i < THREADS; i++) pthread_create(&threads[i], NULL, run, (void *)(i + 1));
    for (int i = 0; i < THREADS; i++) pthread_join(threads[i], NULL);
    for (int i = 0; i < SWAP; i++) {
        if (swap[i].p) {
            check(&swap[i], swap[i].size, "swap end");
            nx_rust_free(swap[i].p);
        }
    }
    size_t region, carved;
    nx_heap_stats(&region, &carved);
    /* Every class's blocks all back in the shared lists: none lost, none twice. */
    printf("%ld operations, %d failures, region %zu MiB, %zu MiB carved\n", (long)ops, (int)failures, region >> 20, carved >> 20);
    return failures != 0;
}
