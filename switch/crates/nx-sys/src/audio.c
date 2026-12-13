/* Sound output for cpal's Nintendo Switch host (switch/third_party/cpal-0.16.0:
 * src/host/horizon), through libnx's audout service: 16-bit stereo at the service's rate
 * (48 kHz), a ring of buffers the service plays in turn. One writer at a time (a lock), as cpal
 * opens one stream.
 *
 * From Lciarallo/horizon-nx (crates/horizon-switch/shim/audio.c, GPL-3.0), its functions renamed
 * nx_audio_*. */
#include <switch.h>
#include <malloc.h>
#include <pthread.h>
#include <string.h>

#define NX_AUDIO_BUFFERS 4

static pthread_mutex_t nx_audio_lock = PTHREAD_MUTEX_INITIALIZER;
static bool nx_audio_ready = false;
static AudioOutBuffer nx_audio_bufs[NX_AUDIO_BUFFERS];
static void *nx_audio_mem[NX_AUDIO_BUFFERS];
static bool nx_audio_in_flight[NX_AUDIO_BUFFERS];
static size_t nx_audio_frame_count = 0;

/* Opens the output once (later calls only report it): frames per buffer, rate, channels. */
bool nx_audio_open(uint32_t frames, uint32_t *rate, uint32_t *channels) {
    pthread_mutex_lock(&nx_audio_lock);
    if (!nx_audio_ready) {
        if (R_FAILED(audoutInitialize())) {
            pthread_mutex_unlock(&nx_audio_lock);
            return false;
        }
        size_t bytes = ((size_t)frames * 2 * sizeof(int16_t) + 0xFFF) & ~(size_t)0xFFF;
        for (int i = 0; i < NX_AUDIO_BUFFERS; i++) {
            nx_audio_mem[i] = memalign(0x1000, bytes);
            if (!nx_audio_mem[i]) {
                pthread_mutex_unlock(&nx_audio_lock);
                return false;
            }
            memset(nx_audio_mem[i], 0, bytes);
            nx_audio_bufs[i].next = NULL;
            nx_audio_bufs[i].buffer = nx_audio_mem[i];
            nx_audio_bufs[i].buffer_size = bytes;
            nx_audio_bufs[i].data_size = (u64)frames * 2 * sizeof(int16_t);
            nx_audio_bufs[i].data_offset = 0;
            nx_audio_in_flight[i] = false;
        }
        if (R_FAILED(audoutStartAudioOut())) {
            audoutExit();
            pthread_mutex_unlock(&nx_audio_lock);
            return false;
        }
        nx_audio_frame_count = frames;
        nx_audio_ready = true;
    }
    *rate = audoutGetSampleRate();
    *channels = 2;
    pthread_mutex_unlock(&nx_audio_lock);
    return true;
}

/* Frames each buffer holds (what `nx_audio_write` takes). */
uint32_t nx_audio_frames(void) { return (uint32_t)nx_audio_frame_count; }

/* Plays one buffer of interleaved stereo samples (`nx_audio_frames` frames), waiting for the
 * service to give one back when all are queued. */
bool nx_audio_write(const int16_t *samples) {
    pthread_mutex_lock(&nx_audio_lock);
    if (!nx_audio_ready) {
        pthread_mutex_unlock(&nx_audio_lock);
        return false;
    }
    int slot = -1;
    for (int i = 0; i < NX_AUDIO_BUFFERS; i++) {
        if (!nx_audio_in_flight[i]) { slot = i; break; }
    }
    while (slot < 0) {
        AudioOutBuffer *released = NULL;
        u32 count = 0;
        Result rc = audoutWaitPlayFinish(&released, &count, 100000000ULL /* 100 ms */);
        if (R_SUCCEEDED(rc) && released && count > 0) {
            for (int i = 0; i < NX_AUDIO_BUFFERS; i++) {
                if (&nx_audio_bufs[i] == released) {
                    nx_audio_in_flight[i] = false;
                    slot = i;
                }
            }
        }
        /* More may have finished at once. */
        while (R_SUCCEEDED(audoutGetReleasedAudioOutBuffer(&released, &count)) && released && count > 0) {
            for (int i = 0; i < NX_AUDIO_BUFFERS; i++) {
                if (&nx_audio_bufs[i] == released) {
                    nx_audio_in_flight[i] = false;
                    if (slot < 0) slot = i;
                }
            }
        }
    }
    size_t bytes = nx_audio_frame_count * 2 * sizeof(int16_t);
    memcpy(nx_audio_mem[slot], samples, bytes);
    armDCacheFlush(nx_audio_mem[slot], bytes);
    nx_audio_in_flight[slot] = true;
    bool ok = R_SUCCEEDED(audoutAppendAudioOutBuffer(&nx_audio_bufs[slot]));
    if (!ok) nx_audio_in_flight[slot] = false;
    pthread_mutex_unlock(&nx_audio_lock);
    return ok;
}
