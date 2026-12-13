"""Read the C ABI of libnx/devkitA64 newlib: type sizes, struct field offsets, constants.

The values come from the real headers: a C file is compiled with devkitA64's gcc, and each
value becomes the size of a global array, which `nm -S` prints. Nothing runs on the Switch.

Usage: python switch/tools/libc_probe.py [names.txt] > probe.txt
names.txt lists extra constant names (one per line), such as every `pub const` of the libc port.
Output lines: `size <type> <n>`, `align <type> <n>`, `offset <type>.<field> <n>`, `const <NAME> <n>`,
`undef <NAME>` (not a macro in these headers).
"""

import os
import re
import subprocess
import sys
import tempfile

DEVKITPRO = os.environ.get("DEVKITPRO_WIN", r"C:\devkitPro")
GCC = os.path.join(DEVKITPRO, "devkitA64", "bin", "aarch64-none-elf-gcc.exe")
NM = os.path.join(DEVKITPRO, "devkitA64", "bin", "aarch64-none-elf-nm.exe")

HEADERS = """
#define _GNU_SOURCE 1
#include <stddef.h>
#include <stdint.h>
#include <limits.h>
#include <errno.h>
#include <fcntl.h>
#include <unistd.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include <sched.h>
#include <pthread.h>
#include <dirent.h>
#include <signal.h>
#include <locale.h>
#include <utime.h>
#include <sys/types.h>
#include <sys/stat.h>
#include <sys/time.h>
#include <sys/statvfs.h>
#include <sys/select.h>
#include <sys/socket.h>
#include <sys/ioctl.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <arpa/inet.h>
#include <netdb.h>
#include <poll.h>
"""

# (rust name, C type)
TYPES = [
    ("c_long", "long"), ("c_int", "int"), ("wchar_t", "wchar_t"), ("size_t", "size_t"),
    ("blkcnt_t", "blkcnt_t"), ("blksize_t", "blksize_t"), ("clockid_t", "clockid_t"),
    ("dev_t", "dev_t"), ("ino_t", "ino_t"), ("off_t", "off_t"), ("fsblkcnt_t", "fsblkcnt_t"),
    ("fsfilcnt_t", "fsfilcnt_t"), ("id_t", "id_t"), ("key_t", "key_t"), ("mode_t", "mode_t"),
    ("nfds_t", "nfds_t"), ("nlink_t", "nlink_t"), ("pthread_t", "pthread_t"),
    ("pthread_key_t", "pthread_key_t"), ("rlim_t", "rlim_t"), ("sa_family_t", "sa_family_t"),
    ("socklen_t", "socklen_t"), ("suseconds_t", "suseconds_t"), ("useconds_t", "useconds_t"),
    ("time_t", "time_t"), ("clock_t", "clock_t"), ("uid_t", "uid_t"), ("gid_t", "gid_t"),
    ("pid_t", "pid_t"), ("ssize_t", "ssize_t"), ("in_addr_t", "in_addr_t"),
    ("in_port_t", "in_port_t"), ("sigset_t", "sigset_t"), ("daddr_t", "daddr_t"),
    ("sbintime_t", "sbintime_t"), ("u_register_t", "u_register_t"),
    ("pthread_attr_t", "pthread_attr_t"), ("pthread_mutex_t", "pthread_mutex_t"),
    ("pthread_mutexattr_t", "pthread_mutexattr_t"), ("pthread_cond_t", "pthread_cond_t"),
    ("pthread_condattr_t", "pthread_condattr_t"), ("pthread_rwlock_t", "pthread_rwlock_t"),
    ("pthread_rwlockattr_t", "pthread_rwlockattr_t"), ("pthread_once_t", "pthread_once_t"),
    ("pthread_barrier_t", "pthread_barrier_t"), ("pthread_barrierattr_t", "pthread_barrierattr_t"),
    ("stat", "struct stat"), ("timespec", "struct timespec"), ("timeval", "struct timeval"),
    ("tm", "struct tm"), ("dirent", "struct dirent"), ("sockaddr", "struct sockaddr"),
    ("sockaddr_in", "struct sockaddr_in"), ("sockaddr_in6", "struct sockaddr_in6"),
    ("sockaddr_storage", "struct sockaddr_storage"), ("in_addr", "struct in_addr"),
    ("in6_addr", "struct in6_addr"), ("addrinfo", "struct addrinfo"), ("hostent", "struct hostent"),
    ("pollfd", "struct pollfd"), ("fd_set", "fd_set"), ("ip_mreq", "struct ip_mreq"),
    ("ipv6_mreq", "struct ipv6_mreq"), ("linger", "struct linger"), ("iovec", "struct iovec"),
    ("msghdr", "struct msghdr"), ("sched_param", "struct sched_param"),
    ("statvfs", "struct statvfs"), ("utimbuf", "struct utimbuf"), ("lconv", "struct lconv"),
    ("rlimit", "struct rlimit"), ("FILE", "FILE"), ("DIR", "DIR"),
]

FIELDS = [
    ("stat", "struct stat", ["st_dev", "st_ino", "st_mode", "st_nlink", "st_uid", "st_gid",
                             "st_rdev", "st_size", "st_atim", "st_mtim", "st_ctim", "st_blksize",
                             "st_blocks"]),
    ("dirent", "struct dirent", ["d_ino", "d_type", "d_name"]),
    ("sockaddr", "struct sockaddr", ["sa_len", "sa_family", "sa_data"]),
    ("sockaddr_in", "struct sockaddr_in", ["sin_len", "sin_family", "sin_port", "sin_addr", "sin_zero"]),
    ("sockaddr_in6", "struct sockaddr_in6", ["sin6_len", "sin6_family", "sin6_port", "sin6_flowinfo",
                                              "sin6_addr", "sin6_scope_id"]),
    ("sockaddr_storage", "struct sockaddr_storage", ["ss_len", "ss_family"]),
    ("addrinfo", "struct addrinfo", ["ai_flags", "ai_family", "ai_socktype", "ai_protocol",
                                     "ai_addrlen", "ai_canonname", "ai_addr", "ai_next"]),
    ("hostent", "struct hostent", ["h_name", "h_aliases", "h_addrtype", "h_length", "h_addr_list"]),
    ("pollfd", "struct pollfd", ["fd", "events", "revents"]),
    ("tm", "struct tm", ["tm_sec", "tm_isdst"]),
    ("pthread_attr_t", "pthread_attr_t", ["stackaddr", "stacksize", "schedparam", "detachstate"]),
    ("msghdr", "struct msghdr", ["msg_name", "msg_namelen", "msg_iov", "msg_iovlen", "msg_control",
                                 "msg_controllen", "msg_flags"]),
    ("linger", "struct linger", ["l_onoff", "l_linger"]),
    ("statvfs", "struct statvfs", ["f_bsize", "f_frsize", "f_blocks", "f_bfree", "f_bavail", "f_files",
                                   "f_ffree", "f_favail", "f_fsid", "f_flag", "f_namemax"]),
]

# Constants std or the libc port use beyond the ones listed in names.txt.
EXTRA_CONSTS = """
AF_INET AF_INET6 AF_UNIX AF_UNSPEC SOCK_STREAM SOCK_DGRAM SOCK_RAW SOCK_NONBLOCK SOCK_CLOEXEC
SOL_SOCKET IPPROTO_IP IPPROTO_IPV6 IPPROTO_TCP IPPROTO_UDP IPPROTO_ICMP IPPROTO_ICMPV6
SO_REUSEADDR SO_KEEPALIVE SO_BROADCAST SO_LINGER SO_RCVBUF SO_SNDBUF SO_RCVTIMEO SO_SNDTIMEO
SO_ERROR SO_TYPE TCP_NODELAY IP_TTL IP_MULTICAST_TTL IP_MULTICAST_LOOP IP_ADD_MEMBERSHIP
IP_DROP_MEMBERSHIP IPV6_V6ONLY IPV6_MULTICAST_LOOP IPV6_JOIN_GROUP IPV6_LEAVE_GROUP
MSG_PEEK MSG_DONTWAIT MSG_NOSIGNAL MSG_WAITALL MSG_OOB SHUT_RD SHUT_WR SHUT_RDWR
FIONBIO FIONREAD POLLIN POLLOUT POLLERR POLLHUP POLLNVAL POLLPRI INADDR_ANY
EAI_AGAIN EAI_BADFLAGS EAI_FAIL EAI_FAMILY EAI_MEMORY EAI_NONAME EAI_SERVICE EAI_SOCKTYPE EAI_SYSTEM
O_RDONLY O_WRONLY O_RDWR O_APPEND O_CREAT O_TRUNC O_EXCL O_NONBLOCK O_CLOEXEC O_DIRECTORY O_NOFOLLOW
O_ACCMODE O_SYNC F_GETFD F_SETFD F_GETFL F_SETFL F_DUPFD F_DUPFD_CLOEXEC FD_CLOEXEC
S_IFMT S_IFREG S_IFDIR S_IFLNK S_IFIFO S_IFSOCK S_IFCHR S_IFBLK
SEEK_SET SEEK_CUR SEEK_END CLOCK_REALTIME CLOCK_MONOTONIC CLOCK_PROCESS_CPUTIME_ID CLOCK_THREAD_CPUTIME_ID
PTHREAD_STACK_MIN PTHREAD_MUTEX_NORMAL PTHREAD_MUTEX_RECURSIVE PTHREAD_MUTEX_ERRORCHECK
PTHREAD_MUTEX_DEFAULT PTHREAD_CREATE_JOINABLE PTHREAD_CREATE_DETACHED
_SC_PAGESIZE _SC_NPROCESSORS_ONLN _SC_NPROCESSORS_CONF PATH_MAX NAME_MAX FD_SETSIZE
SOCK_RDM SOCK_SEQPACKET MSG_EOR MSG_TRUNC MSG_CTRUNC IP_HDRINCL
AT_FDCWD AT_SYMLINK_NOFOLLOW DT_UNKNOWN DT_REG DT_DIR DT_LNK EINTR EAGAIN EWOULDBLOCK EINPROGRESS ENOSYS ENOENT EEXIST
"""


def main():
    names = set(EXTRA_CONSTS.split())
    if len(sys.argv) > 1:
        with open(sys.argv[1], encoding="utf-8") as f:
            names.update(line.strip() for line in f if line.strip())
    # Each item is one value; an item the headers reject (missing type, field or integer
    # constant) is reported as `error <key>` and dropped, then the file is compiled again.
    items = []
    for rust, c in TYPES:
        items.append((f"size__{rust}", [f"P(size__{rust}, sizeof({c}))"]))
        items.append((f"align__{rust}", [f"P(align__{rust}, _Alignof({c}))"]))
    for rust, c, fields in FIELDS:
        for field in fields:
            items.append((f"offset__{rust}__{field}", [f"P(offset__{rust}__{field}, offsetof({c}, {field}))"]))
    for name in sorted(names):
        items.append((f"pos__{name}", [
            f"#ifdef {name}",
            f"P(pos__{name}, ((long long)({name}) >= 0) ? (long long)({name}) : 0)",
            f"P(neg__{name}, ((long long)({name}) < 0) ? -(long long)({name}) : 0)",
            "#else",
            f"P(undef__{name}, 1)",
            "#endif",
        ]))

    failed = []
    inc = [os.path.join(DEVKITPRO, "libnx", "include"), os.path.join(DEVKITPRO, "portlibs", "switch", "include")]
    with tempfile.TemporaryDirectory() as tmp:
        c_path = os.path.join(tmp, "probe.c")
        o_path = os.path.join(tmp, "probe.o")
        while True:
            lines = HEADERS.splitlines() + ["#define P(n, v) char n[v] __attribute__((used));"]
            owner = {}
            for key, body in items:
                for b in body:
                    lines.append(b)
                    owner[len(lines)] = key
            with open(c_path, "w", encoding="utf-8") as f:
                f.write("\n".join(lines) + "\n")
            cmd = [GCC, "-c", "-march=armv8-a+crc+crypto", "-mtune=cortex-a57", "-mtp=soft", "-fPIE",
                   "-D__SWITCH__", "-fno-common", "-w", "-o", o_path, c_path]
            for i in inc:
                cmd += ["-I", i]
            res = subprocess.run(cmd, capture_output=True, text=True)
            if res.returncode == 0:
                break
            bad = {owner[int(m)] for m in re.findall(r"probe\.c:(\d+):\d+: error", res.stderr) if int(m) in owner}
            if not bad:
                sys.stderr.write(res.stderr)
                sys.exit(1)
            failed += sorted(bad)
            items = [it for it in items if it[0] not in bad]
        nm = subprocess.run([NM, "-S", o_path], capture_output=True, text=True, check=True).stdout
    for key in failed:
        print(f"error {key}")

    values = {}
    for line in nm.splitlines():
        parts = line.split()
        if len(parts) == 4:
            values[parts[3]] = int(parts[1], 16)
        elif len(parts) == 3 and parts[1] in "BbCcDd":
            values[parts[2]] = 0  # zero-sized array: nm prints no size
    for sym in sorted(values):
        n = values[sym]
        kind, _, rest = sym.partition("__")
        if kind == "size":
            print(f"size {rest} {n}")
        elif kind == "align":
            print(f"align {rest} {n}")
        elif kind == "offset":
            t, _, field = rest.partition("__")
            print(f"offset {t}.{field} {n}")
        elif kind == "pos":
            neg = values.get("neg__" + rest, 0)
            print(f"const {rest} {-neg if neg else n}")
        elif kind == "undef":
            print(f"undef {rest}")


if __name__ == "__main__":
    main()
