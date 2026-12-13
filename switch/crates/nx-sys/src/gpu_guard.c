/* A guard on the lists of one GPU submission in switch-mesa's libdrm_nouveau (devkitPro's
 * portlibs, linked by build.rs), and their highest counts for the memory log.
 *
 * A submission (a "krec") holds at most 512 push entries (each a run of commands, or a buffer the
 * GPU reads commands from) and 1024 buffers. nouveau_pushbuf_space submits first when the pushes
 * its caller announces would not fit; nouveau_pushbuf_data adds one entry, two after new commands,
 * without looking, so a caller that announced too few writes past push[511], over the counts that
 * follow it. Lciarallo/horizon-nx (GPL-3.0) guards that list on the console by wrapping these two
 * functions as well. On the console, build35 (08/12/2026) froze 25 to 55 s after its first frame in a
 * world, its main thread waiting with no CPU time and nothing else running, as chunks came in fast
 * (the first build whose chunk workers were not held up by newlib's heap lock).
 *
 * Here: nouveau_pushbuf_space also submits first while fewer than PUSH_MARGIN entries or
 * BUFFER_MARGIN buffers would be left (Mesa calls it before each indirect draw and whenever its
 * command buffer is full, points where it may submit anyway), by announcing more pushes than fit.
 * nouveau_pushbuf_data, with no room left for its entries, submits (nouveau_pushbuf_kick) and lists
 * its buffer again, which the submission let go of.
 *
 * The private parts of the library are not in its headers. Their places, read from its machine code
 * (aarch64-none-elf-objdump -d on pushbuf.o): the krec at byte 72 of the pushbuf; in it `next`, then
 * buffer[1024] of 24 bytes and push[512] of 24 bytes, then nr_buffer (0x9008) and nr_push (0x900C).
 * Counts outside 0..1024 and 0..512 mean another version of the library: the guard then stands
 * aside, and the log says so.
 *
 * Below, the same for the submission itself (libnx's nvGpuChannelKickoff), which is where build36
 * froze. */
#include <stdatomic.h>
#include <stdbool.h>
#include <stdint.h>
#include <switch.h>

struct nouveau_pushbuf;
struct nouveau_bo;
struct nouveau_object;
struct nouveau_pushbuf_refn {
    struct nouveau_bo *bo;
    uint32_t flags;
};

int __real_nouveau_pushbuf_space(struct nouveau_pushbuf *push, uint32_t dwords, uint32_t relocs, uint32_t pushes);
void __real_nouveau_pushbuf_data(struct nouveau_pushbuf *push, struct nouveau_bo *bo, uint64_t offset,
                                 uint64_t length);
int nouveau_pushbuf_kick(struct nouveau_pushbuf *push, struct nouveau_object *channel);
int nouveau_pushbuf_refn(struct nouveau_pushbuf *push, struct nouveau_pushbuf_refn *refs, int nr);

#define MAX_PUSH 512
#define MAX_BUFFERS 1024
#define PUSH_MARGIN 64
#define BUFFER_MARGIN 128
#define KREC_AT 72
#define CHANNEL_AT 8
#define NR_BUFFER_AT 0x9008
#define NR_PUSH_AT 0x900C
/* nouveau.h's NOUVEAU_BO_RD. */
#define BO_RD 0x100

static _Atomic uint32_t most_pushes, most_buffers, early, rescued, odd;

/* The krec's counts, or NULL when they don't look like this library's. */
static int32_t *counts(struct nouveau_pushbuf *push) {
    char *krec = *(char **)((char *)push + KREC_AT);
    if (!krec) return 0;
    int32_t *n = (int32_t *)(krec + NR_BUFFER_AT);
    if (n[0] < 0 || n[0] > MAX_BUFFERS || n[1] < 0 || n[1] > MAX_PUSH) {
        atomic_fetch_add_explicit(&odd, 1, memory_order_relaxed);
        return 0;
    }
    if ((uint32_t)n[0] > atomic_load_explicit(&most_buffers, memory_order_relaxed))
        atomic_store_explicit(&most_buffers, (uint32_t)n[0], memory_order_relaxed);
    if ((uint32_t)n[1] > atomic_load_explicit(&most_pushes, memory_order_relaxed))
        atomic_store_explicit(&most_pushes, (uint32_t)n[1], memory_order_relaxed);
    return n;
}

int __wrap_nouveau_pushbuf_space(struct nouveau_pushbuf *push, uint32_t dwords, uint32_t relocs, uint32_t pushes) {
    int32_t *n = counts(push);
    /* The library submits first when nr_push + pushes + 1 > 511. */
    if (n && (n[1] + (int64_t)pushes + 1 + PUSH_MARGIN > MAX_PUSH - 1 || n[0] + BUFFER_MARGIN > MAX_BUFFERS)) {
        atomic_fetch_add_explicit(&early, 1, memory_order_relaxed);
        pushes = MAX_PUSH;
    }
    return __real_nouveau_pushbuf_space(push, dwords, relocs, pushes);
}

void __wrap_nouveau_pushbuf_data(struct nouveau_pushbuf *push, struct nouveau_bo *bo, uint64_t offset,
                                 uint64_t length) {
    int32_t *n = counts(push);
    if (n && n[1] + 2 > MAX_PUSH) {
        atomic_fetch_add_explicit(&rescued, 1, memory_order_relaxed);
        nouveau_pushbuf_kick(push, *(struct nouveau_object **)((char *)push + CHANNEL_AT));
        if (bo) {
            struct nouveau_pushbuf_refn ref = {bo, BO_RD};
            nouveau_pushbuf_refn(push, &ref, 1);
        }
    }
    __real_nouveau_pushbuf_data(push, bo, offset, length);
}

/* The submission. On the console, build36 (09/12/2026) froze 4 s after its first frame in a world:
 * the render thread at 100 % of a core, every sample on one instruction of pushbuf_submit. That is
 * the library's way out when nvGpuChannelKickoff fails: it then walks each command buffer of the
 * submission to print it, but its print is compiled out, and with it the step to the next word, so
 * the walk never ends (`cmp x2, x1; b.lo` on itself, in pushbuf_submit's machine code). libnx
 * already tries again, every 100 ms, while the GPU's service answers "busy"; any other answer ended
 * the game there.
 *
 * Here: the answer and the channel's own report of what went wrong (its error notification and
 * error info, set by the system when the GPU faults or times out) are kept for the log
 * (nx_gpu_kick_stats); the submission is tried again for up to KICK_TRIES * KICK_WAIT_NS; then
 * the queued entries are dropped and success is reported, so the game goes on, whatever it then
 * draws, and the log can tell. */
#define KICK_TRIES 200
#define KICK_WAIT_NS 25000000ull

Result __real_nvGpuChannelKickoff(NvGpuChannel *c);
Result __real_nvGpuChannelAppendEntry(NvGpuChannel *c, iova_t start, size_t num_cmds, u32 flags,
                                      u32 flush_threshold);

static _Atomic uint32_t kick_failed, kick_recovered, kick_dropped, kick_first, kick_last, append_failed,
    append_last;
/* The first failure's report: notification (info32, info16, status), error info (type, info[0..3]),
 * and whether each was read (bit 0 the notification, bit 1 the error info). */
static _Atomic uint32_t report[9];
static _Atomic uint32_t reported;

static void read_report(NvGpuChannel *c) {
    uint32_t expected = 0;
    if (!atomic_compare_exchange_strong(&reported, &expected, 1)) return;
    uint32_t read = 0;
    NvNotification n = {0};
    if (R_SUCCEEDED(nvGpuChannelGetErrorNotification(c, &n))) {
        read |= 1;
        atomic_store(&report[0], n.info32);
        atomic_store(&report[1], n.info16);
        atomic_store(&report[2], n.status);
    }
    NvError e = {0};
    if (R_SUCCEEDED(nvGpuChannelGetErrorInfo(c, &e))) {
        read |= 2;
        atomic_store(&report[3], e.type);
        for (int i = 0; i < 4; i++) atomic_store(&report[4 + i], e.info[i]);
    }
    atomic_store(&report[8], read);
}

Result __wrap_nvGpuChannelKickoff(NvGpuChannel *c) {
    Result rc = __real_nvGpuChannelKickoff(c);
    if (R_SUCCEEDED(rc)) return rc;
    if (atomic_fetch_add(&kick_failed, 1) == 0) atomic_store(&kick_first, rc);
    atomic_store(&kick_last, rc);
    read_report(c);
    for (int i = 0; i < KICK_TRIES; i++) {
        svcSleepThread(KICK_WAIT_NS);
        rc = __real_nvGpuChannelKickoff(c);
        if (R_SUCCEEDED(rc)) {
            atomic_fetch_add(&kick_recovered, 1);
            return rc;
        }
        atomic_store(&kick_last, rc);
    }
    atomic_fetch_add(&kick_dropped, 1);
    c->num_entries = 0;
    return 0;
}

/* pushbuf_submit does not look at what this returns: an entry left out (the queue full, the
 * submission before it failed) is only counted here. */
Result __wrap_nvGpuChannelAppendEntry(NvGpuChannel *c, iova_t start, size_t num_cmds, u32 flags,
                                      u32 flush_threshold) {
    Result rc = __real_nvGpuChannelAppendEntry(c, start, num_cmds, flags, flush_threshold);
    if (R_FAILED(rc)) {
        atomic_fetch_add(&append_failed, 1);
        atomic_store(&append_last, rc);
    }
    return rc;
}

/* For the log: the failed submissions, those a later try sent, those dropped, the first and the
 * last answer, the entries left out and the last answer for them, then the first failure's report
 * (as `report` above). */
void nx_gpu_kick_stats(uint32_t out[16]) {
    out[0] = atomic_load(&kick_failed);
    out[1] = atomic_load(&kick_recovered);
    out[2] = atomic_load(&kick_dropped);
    out[3] = atomic_load(&kick_first);
    out[4] = atomic_load(&kick_last);
    out[5] = atomic_load(&append_failed);
    out[6] = atomic_load(&append_last);
    for (int i = 0; i < 9; i++) out[7 + i] = atomic_load(&report[i]);
}

/* For the memory log: the most entries and buffers a submission held when the guard looked, the
 * early submissions, the rescues, and the counts that did not look like this library's. */
void nx_gpu_push_stats(uint32_t out[5]) {
    out[0] = atomic_load_explicit(&most_pushes, memory_order_relaxed);
    out[1] = atomic_load_explicit(&most_buffers, memory_order_relaxed);
    out[2] = atomic_load_explicit(&early, memory_order_relaxed);
    out[3] = atomic_load_explicit(&rescued, memory_order_relaxed);
    out[4] = atomic_load_explicit(&odd, memory_order_relaxed);
}
