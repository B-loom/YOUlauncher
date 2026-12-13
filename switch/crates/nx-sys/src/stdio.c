// The process's stdout and stderr (file descriptors 1 and 2), which never fail.
//
// Rust's println! and eprintln! panic when the write fails, and the game's panics abort the
// process. Started through nxlink (switch/test-console.ps1), the game's output went to the PC's
// socket (nxlinkConnectToHost redirecting 1 and 2): once the PC stopped listening, the engine's
// next message ended the game on "the software was closed because an error occurred" (build37,
// 09/12/2026, its "run timed out" message 20 s after the test script stopped).
//
// Here 1 and 2 stay newlib's standard devices, and this device is put in their place
// (devoptab_list[STD_OUT] and [STD_ERR]): a write goes to the PC while it listens, else to
// console.log on the SD card, and always tells the caller it was written.

#include <stdatomic.h>
#include <sys/iosupport.h>
#include <sys/socket.h>
#include <unistd.h>

// nxlink's socket to the PC; -1 without one, and from its first failed write on.
static _Atomic int pc = -1;
// console.log; -1 when it could not be created.
static _Atomic int file = -1;

// The whole of `ptr` to the PC; 0 when the PC no longer takes it (it is then dropped for good).
static int to_pc(const char *ptr, size_t len) {
    int s = atomic_load(&pc);
    if (s < 0) return 0;
    size_t done = 0;
    while (done < len) {
        ssize_t n = send(s, ptr + done, len - done, 0);
        if (n <= 0) {
            atomic_store(&pc, -1);
            return 0;
        }
        done += (size_t)n;
    }
    return 1;
}

static ssize_t out_write(struct _reent *r, void *fd, const char *ptr, size_t len) {
    (void)r;
    (void)fd;
    if (!to_pc(ptr, len)) {
        int f = atomic_load(&file);
        if (f >= 0) (void)!write(f, ptr, len);
    }
    return (ssize_t)len;
}

static const devoptab_t out_device = {
    .name = "stdio",
    .write_r = out_write,
};

// From now on stdout and stderr go to console.log (`console`, an open file; -1 for nowhere).
void nx_stdio_init(int console) {
    atomic_store(&file, console);
    devoptab_list[STD_OUT] = &out_device;
    devoptab_list[STD_ERR] = &out_device;
}

// From now on they go to the PC (nxlink's socket) instead, while it takes them.
void nx_stdio_to_pc(int socket) {
    atomic_store(&pc, socket);
}

// The line to the PC only (the log's own lines, already on the SD card); 1 if the PC took it.
int nx_stdio_pc_write(const char *ptr, size_t len) {
    return to_pc(ptr, len);
}
