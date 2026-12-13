"""Reads the samples of the Switch homebrew's threads (`console.ps1 echantillons`, nx-sys `sample`)
and names their functions from the homebrew's ELF.

    python tools/samples.py <samples.bin> [youlauncher-switch.elf] [--top N] [--out report.txt]

For each thread that ran: its CPU time over the run (the kernel's count), then the functions its
program counter was in (self), and the functions found anywhere in its sampled stacks (inclusive:
the program counter and the return addresses found on the stack, each function counted once per
sample). The engine has no frame pointers: the return addresses are the stack's words that point
just after a call, mostly those of the calls under way, sometimes stale ones.

The ELF must be the one of the build that ran (switch\\build.ps1 writes it to
target\\aarch64-nintendo-switch-libnx\\release\\youlauncher-switch.elf). devkitPro's
aarch64-none-elf-nm names the functions.
"""

import bisect
import collections
import os
import re
import struct
import subprocess
import sys

TICKS_PER_SECOND = 19_200_000
MAGIC = 0x3153584E  # "NXS1"
OUTSIDE = 0xFFFFFFFF


def read_samples(path):
    data = open(path, 'rb').read()
    words = struct.unpack('<%dI' % (len(data) // 4), data[: len(data) // 4 * 4])
    if not words or words[0] != MAGIC:
        sys.exit(f'{path}: not a sample file (NXS1)')
    base = words[1] | words[2] << 32
    code_len, rate, rounds = words[3], words[4], words[5]
    samples = []  # (thread, pc, lr, [returns])
    threads = {}  # thread -> (ticks, samples)
    failures = {}  # thread -> (handle, what, result)
    i = 6
    while i < len(words):
        tag = words[i]
        if tag == 1:
            thread, pc, lr, n = words[i + 1 : i + 5]
            samples.append((thread, pc, lr, list(words[i + 5 : i + 5 + n])))
            i += 5 + n
        elif tag == 2:
            thread, lo, hi, count = words[i + 1 : i + 5]
            threads[thread] = (lo | hi << 32, count)
            i += 5
        elif tag == 3:
            thread, handle, what, rc = words[i + 1 : i + 5]
            failures[thread] = (handle, what, rc)
            i += 5
        else:
            sys.exit(f'{path}: unknown record {tag} at word {i}')
    return base, code_len, rate, rounds, samples, threads, failures


def symbols(elf):
    # DEVKITPRO may hold an MSYS path (/opt/devkitpro): the Windows default otherwise.
    roots = [os.environ.get('DEVKITPRO_WIN', ''), os.environ.get('DEVKITPRO', ''), r'C:\devkitPro']
    nm = next((p for p in (os.path.join(r, 'devkitA64', 'bin', 'aarch64-none-elf-nm.exe') for r in roots if r)
               if os.path.exists(p)), 'aarch64-none-elf-nm')
    out = subprocess.run([nm, '-n', '-C', '--defined-only', elf], capture_output=True, text=True, errors='replace')
    if out.returncode != 0:
        sys.exit(f'{nm}: {out.stderr.strip()}')
    starts, names = [], []
    for line in out.stdout.splitlines():
        parts = line.split(' ', 2)
        if len(parts) == 3 and parts[1] in 'tTwW':
            starts.append(int(parts[0], 16))
            names.append(parts[2])
    return starts, names


HASH = re.compile(r'::h[0-9a-f]{16}$')


def short(name, width=150):
    name = HASH.sub('', name)
    return name if len(name) <= width else name[: width - 1] + '…'


def option(name):
    """The value after `name` on the command line, or None."""
    if name in sys.argv[1:-1]:
        return sys.argv[sys.argv.index(name) + 1]
    return None


def main():
    top, out = option('--top'), option('--out')
    args = [a for a in sys.argv[1:] if not a.startswith('--') and a not in (top, out)]
    top = int(top) if top else 12
    if not args:
        sys.exit(__doc__)
    if out:
        sys.stdout = open(out, 'w', encoding='utf-8')
    else:
        sys.stdout.reconfigure(encoding='utf-8')
    here = os.path.dirname(os.path.abspath(__file__))
    elf = args[1] if len(args) > 1 else os.path.join(
        here, '..', 'target', 'aarch64-nintendo-switch-libnx', 'release', 'youlauncher-switch.elf')
    base, code_len, rate, rounds, samples, threads, failures = read_samples(args[0])
    starts, names = symbols(elf)

    def function(offset):
        if offset == OUTSIDE:
            return '(hors du code du homebrew : système, pile)'
        i = bisect.bisect_right(starts, offset) - 1
        return names[i] if i >= 0 else f'?{offset:#x}'

    seconds = rounds / rate if rate else 0
    print(f'{len(samples)} échantillons, {rounds} tours à {rate}/s ({seconds:.1f} s), '
          f'homebrew chargé à {base:#x}, {code_len / 1e6:.1f} Mo de code')
    by_thread = collections.defaultdict(list)
    for s in samples:
        by_thread[s[0]].append(s)
    overall = collections.Counter()
    order = sorted(threads, key=lambda t: -threads[t][0])
    for thread in order:
        ticks, count = threads[thread]
        cpu = ticks / TICKS_PER_SECOND
        if count == 0:
            continue
        own = by_thread.get(thread, [])
        self_counts = collections.Counter(function(s[1]) for s in own)
        inclusive = collections.Counter()
        for s in own:
            inclusive.update({function(o) for o in [s[1], *s[3]]})
        overall.update(self_counts)
        share = f'{100 * cpu / seconds:.0f} % d\'un cœur' if seconds else ''
        print(f'\nthread {thread} : {cpu:.2f} s de CPU ({share}), {count} échantillons')
        print('  soi-même :')
        for name, n in self_counts.most_common(top):
            print(f'    {100 * n / len(own):5.1f} %  {short(name)}')
        print('  inclus (pile) :')
        for name, n in inclusive.most_common(top + 8):
            print(f'    {100 * n / len(own):5.1f} %  {short(name)}')
    what = {1: 'son temps CPU', 2: 'la pause', 3: 'ses registres'}
    for thread, (handle, why, rc) in sorted(failures.items()):
        print(f'thread {thread} (handle {handle:#x}) : refus pour {what.get(why, why)}, résultat {rc:#x}')
    print('\ntous les threads, soi-même :')
    total = sum(overall.values())
    for name, n in overall.most_common(top * 2):
        print(f'  {100 * n / total:5.1f} %  {short(name)}')


if __name__ == '__main__':
    main()
