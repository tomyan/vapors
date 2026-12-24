"""E599 job 9: live bytes (the test allocator) and resident memory (VmRSS) after each part, at the 64 MiB cap, 3000
rows, one sequence per process (E599_SEQ, E599_CAP=64M), for M and M2 (main, the A/A control) and C, ROUNDS processes
each. Per sequence and part: main's live bytes, C - main and M2 - M; main's median VmRSS, C - main and M2 - M (medians
over rounds); then the largest of each over the sequence and its value at the last part. Refuses a line of unknown
shape, a process without its sequence's parts, parts that differ between processes, and live bytes that differ
between processes of one arm (allocation here is deterministic: job 5). Usage: bytes.py BYTES_DIR"""
import re, statistics as st, sys
from collections import defaultdict
from pathlib import Path

ARMS, ROUNDS = ["M", "M2", "C"], 3
SEQUENCES = ["alternating", "partial-updates", "competing"]
SHAPE = re.compile(r'^E566T cap=64M sequence=([a-z-]+) part=((?:Update|Release)\("[a-z0-9-]+"\)) unheld=(\d+) '
                   r'indirect_shapings=\d+ live=(-?\d+) layouts_before_trim=\d+ layouts_after_trim=\d+ '
                   r'shapes_before_trim=\d+ shapes_after_trim=\d+ hidden=(?:true|false) rss_kib=(\d+)$')


def load(path, seq):
    rows = []
    for n, line in enumerate(path.read_text().splitlines(), 1):
        m = SHAPE.match(line)
        if not m or m[1] != seq:
            sys.exit(f"refused: {path}:{n}: a line of unknown shape or another sequence")
        rows.append((m[2], int(m[3]), int(m[4]), int(m[5])))
    if not rows:
        sys.exit(f"refused: {path}: no lines")
    return rows


def mib(b):
    return f"{b / 2**20:+.1f}"


def main(bytes_dir):
    for seq in SEQUENCES:
        procs = defaultdict(list)
        for arm in ARMS:
            for k in range(1, ROUNDS + 1):
                procs[arm].append(load(Path(bytes_dir) / f"{arm}-{seq}-{k}.txt", seq))
        parts = [r[0] for r in procs["M"][0]]
        for arm in ARMS:
            for rows in procs[arm]:
                if [r[0] for r in rows] != parts:
                    sys.exit(f"refused: {seq} {arm}: parts differ")
                if [r[2] for r in rows] != [r[2] for r in procs[arm][0]]:
                    sys.exit(f"refused: {seq} {arm}: live bytes differ between processes")
        live = {a: [r[2] for r in procs[a][0]] for a in ARMS}
        rss = {a: [st.median(p[i][3] for p in procs[a]) * 1024 for i in range(len(parts))] for a in ARMS}
        print(f"{seq} (64M cap, {ROUNDS} processes per arm):")
        for name, d in (("live", live), ("VmRSS", rss)):
            c = [x - y for x, y in zip(d["C"], d["M"])]
            aa = [x - y for x, y in zip(d["M2"], d["M"])]
            j = max(range(len(parts)), key=lambda i: abs(c[i]))
            print(f"  {name}: main peak {max(d['M']) / 2**20:.1f} MiB, C peak {max(d['C']) / 2**20:.1f} MiB; C-main largest "
                  f"{mib(c[j])} MiB at {parts[j]} (M2-M there {mib(aa[j])}), at the end {mib(c[-1])} MiB "
                  f"(M2-M {mib(aa[-1])}); largest |M2-M| {max(abs(x) for x in aa) / 2**20:.1f} MiB")
        for i, part in enumerate(parts):
            print(f"    {part}: live main {live['M'][i] / 2**20:.1f}, C-main {mib(live['C'][i] - live['M'][i])}, "
                  f"M2-M {mib(live['M2'][i] - live['M'][i])}; VmRSS main {rss['M'][i] / 2**20:.1f}, "
                  f"C-main {mib(rss['C'][i] - rss['M'][i])}, M2-M {mib(rss['M2'][i] - rss['M'][i])} MiB")


if __name__ == "__main__":
    main(sys.argv[1])
