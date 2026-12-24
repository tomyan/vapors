"""E599 job 9: live bytes (the test allocator) and resident memory (VmRSS) after each part, at the 64 MiB cap, 3000
rows, one sequence per process (E599_SEQ, E599_CAP=64M), for M and M2 (main, the A/A control) and C, ROUNDS processes
each. Per sequence and part: main's live bytes, C - main and M2 - M; main's median VmRSS, C - main and M2 - M (medians
over rounds); then the largest of each over the sequence and its value at the last part. Refuses a line of unknown
shape, round files missing or extra (exactly ROUNDS per arm and sequence), parts that differ between processes
(naming the file and round), and a live spread within an arm over LIVE_SPREAD_MAX at any part (naming arm, part
and the files). Live bytes are medians over an arm's processes, and the largest live and VmRSS spreads (max - min)
within an arm are printed: allocation does not repeat exactly between processes (job 9: 12,544 B on alternating and
partial-updates, 218,480 B on competing), so job 9's first analysis, which refused any difference, is kept as
bytes-v1.py; bytes-v2.py is the version the E602 validation checked. Usage: bytes.py BYTES_DIR"""
import re, statistics as st, sys
from collections import defaultdict
from pathlib import Path

ARMS, ROUNDS = ["M", "M2", "C"], 3
LIVE_SPREAD_MAX = 1 << 20  # job 9's largest live spread within an arm was 218,480 B; about 5x that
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


def round_files(bytes_dir):
    expected = {f"{a}-{s}-{k}.txt" for a in ARMS for s in SEQUENCES for k in range(1, ROUNDS + 1)}
    present = {p.name for p in Path(bytes_dir).glob("*.txt") if p.name != "verdict.txt"}
    for name in sorted(present - expected):
        sys.exit(f"refused: {Path(bytes_dir) / name}: not one of ROUNDS={ROUNDS} round files of {ARMS} x {SEQUENCES}")
    for name in sorted(expected - present):
        sys.exit(f"refused: {Path(bytes_dir) / name}: missing")


def spread(procs, arm, parts, col, files):
    """The largest max - min within `arm` over the parts, and where."""
    worst = max(range(len(parts)), key=lambda i: max(p[i][col] for p in procs[arm]) - min(p[i][col] for p in procs[arm]))
    values = [p[worst][col] for p in procs[arm]]
    return max(values) - min(values), parts[worst], files[arm]


def main(bytes_dir):
    round_files(bytes_dir)
    for seq in SEQUENCES:
        procs, files = defaultdict(list), defaultdict(list)
        for arm in ARMS:
            for k in range(1, ROUNDS + 1):
                path = Path(bytes_dir) / f"{arm}-{seq}-{k}.txt"
                procs[arm].append(load(path, seq))
                files[arm].append(path.name)
        parts = [r[0] for r in procs["M"][0]]
        for arm in ARMS:
            for k, rows in enumerate(procs[arm], 1):
                if [r[0] for r in rows] != parts:
                    sys.exit(f"refused: {seq}: {files[arm][k - 1]} (arm {arm}, round {k}): its parts differ from "
                             f"{files['M'][0]}'s")
        live_spread = {a: spread(procs, a, parts, 2, files) for a in ARMS}
        for arm, (size, part, names) in live_spread.items():
            if size > LIVE_SPREAD_MAX:
                sys.exit(f"refused: {seq}: live spread within arm {arm} is {size} B at {part}, over "
                         f"LIVE_SPREAD_MAX {LIVE_SPREAD_MAX} B ({', '.join(names)})")
        rss_spread = {a: spread(procs, a, parts, 3, files) for a in ARMS}
        live = {a: [st.median(p[i][2] for p in procs[a]) for i in range(len(parts))] for a in ARMS}
        rss = {a: [st.median(p[i][3] for p in procs[a]) * 1024 for i in range(len(parts))] for a in ARMS}
        print(f"{seq} (64M cap, {ROUNDS} processes per arm):")
        print("  largest spread within an arm (max - min over its processes): live "
              + ", ".join(f"{a} {live_spread[a][0]} B at {live_spread[a][1]}" for a in ARMS) + "; VmRSS "
              + ", ".join(f"{a} {rss_spread[a][0] / 1024:.1f} MiB at {rss_spread[a][1]}" for a in ARMS))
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
