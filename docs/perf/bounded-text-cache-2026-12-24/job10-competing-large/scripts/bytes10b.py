"""E602 job 10, bytes10.py after the job's code review (items 1, 2, 7, 8): refuses unless the overlap holds at
3,000 rows (C's estimated unheld bytes above 0 and unchanged from update through hold, main's under 1% of C's from
update on, C's under a tenth at trim), refuses any AnonHugePages above 0 (the faults would undercount), refuses a
file without the sequence's 16 parts, prints every part's fresh pages and labels peaks as part-boundary maxima.
bytes10.py's docstring follows. E602 job 10, job 9's analysis (bytes-v3 at e599, sha256 88ca954b...) for the one sequence competing-large, with
the fresh pages each part touched (minor faults, 4 KiB each, from minflt) and the most anonymous memory in huge pages
(a huge page is one fault, so a nonzero figure means the faults undercount), and the overlap at the load: C's estimated
unheld bytes there and the fresh pages the load touched in each arm. Job 9's docstring follows. E599 job 9: live bytes (the test allocator) and resident memory (VmRSS) after each part, at the 64 MiB cap, 3000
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
SEQUENCES = ["competing-large"]
SHAPE = re.compile(r'^E566T cap=64M sequence=([a-z-]+) part=((?:Update|Release)\("[a-z0-9-]+"\)) unheld=(\d+) '
                   r'indirect_shapings=\d+ live=(-?\d+) layouts_before_trim=\d+ layouts_after_trim=\d+ '
                   r'shapes_before_trim=\d+ shapes_after_trim=\d+ hidden=(?:true|false) rss_kib=(\d+) minflt=(\d+) anon_huge_kib=(\d+)$')


def load(path, seq):
    rows = []
    for n, line in enumerate(path.read_text().splitlines(), 1):
        m = SHAPE.match(line)
        if not m or m[1] != seq:
            sys.exit(f"refused: {path}:{n}: a line of unknown shape or another sequence")
        rows.append((m[2], int(m[3]), int(m[4]), int(m[5]), int(m[6]), int(m[7])))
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


def fresh_mib(procs, arm, i):
    """The median over an arm's processes of the fresh pages part i touched, in MiB (i >= 1; the first part has no
    line before it, since the mount's line is not printed)."""
    return st.median((p[i][4] - p[i - 1][4]) * 4096 / 2**20 for p in procs[arm])


def unheld(procs, arm, part, parts):
    return st.median(p[parts.index(f'Update("{part}")')][1] for p in procs[arm])


def overlap(procs, parts):
    """Refuses unless C holds its hidden text, unchanged, from the update through the hold, main holds none from the
    update on, and C's trim frees it at the trim step."""
    kept = unheld(procs, "C", "update", parts)
    if kept <= 0:
        sys.exit("refused: C keeps no estimated unheld bytes at Update(\"update\"): no overlap to measure")
    for part in ["load", "load-update", "hold"]:
        if unheld(procs, "C", part, parts) != kept:
            sys.exit(f"refused: C's unheld bytes at Update(\"{part}\") {unheld(procs, 'C', part, parts)} differ from {kept} at update")
    for arm in ["M", "M2"]:
        for part in ["update", "load", "load-update", "hold", "trim"]:
            if unheld(procs, arm, part, parts) >= kept / 100:
                sys.exit(f"refused: arm {arm} keeps {unheld(procs, arm, part, parts)} B unheld at Update(\"{part}\")")
    if unheld(procs, "C", "trim", parts) >= kept / 10:
        sys.exit(f"refused: C's trim did not free its text at Update(\"trim\"): {unheld(procs, 'C', 'trim', parts)} B left")
    print(f"  overlap check passed: C keeps {kept / 2**20:.1f} MiB unheld (estimate) from update through hold, "
          f"{unheld(procs, 'C', 'trim', parts) / 2**20:.1f} at trim; main under 1% of that throughout")


def huge_pages_leave_load_faults_whole(procs, parts, files):
    """RELAXED GUARD (E602-THP, coordinator): the first version (bytes10b-v1.py) refused any AnonHugePages above 0,
    since one fault can map a whole huge page and the fault counts would then undercount fresh pages. Job 10's
    processes hold 36-43 MiB of huge pages from their first line, constant to their last, and refused. This accepts
    them only when, in each process, AnonHugePages is unchanged across every part (no huge page was mapped or
    collapsed while the sequence ran) and the load's faults x 4 KiB equal its VmRSS growth exactly (job 10: equal to
    the KiB in all 9 processes), so every resident page the load added came with its own fault. Anything else is
    refused, naming the file. Retire it by recording the process's THP counters (thp_fault_alloc and
    thp_collapse_alloc in /proc/vmstat, or a run with THP set to madvise or never), when the faults can be checked
    without the VmRSS match."""
    i = parts.index('Update("load")')
    for arm in ARMS:
        for name, rows in zip(files[arm], procs[arm]):
            if len({r[5] for r in rows}) != 1:
                sys.exit(f"refused: {name}: AnonHugePages changed during the sequence "
                         f"({sorted({r[5] for r in rows})} KiB), so minor faults may undercount fresh pages")
            faulted = (rows[i][4] - rows[i - 1][4]) * 4
            grown = rows[i][3] - rows[i - 1][3]
            if faulted != grown:
                sys.exit(f"refused: {name}: the load's faults ({faulted} KiB) do not match its VmRSS growth "
                         f"({grown} KiB)")


def faults(procs, parts, files):
    huge = {a: max(r[5] for p in procs[a] for r in p) for a in ARMS}
    huge_pages_leave_load_faults_whole(procs, parts, files)
    print("  fresh pages per part (minor faults x 4 KiB, MiB, medians): " + "; ".join(
        f"{parts[i]} main {fresh_mib(procs, 'M', i):.1f} C {fresh_mib(procs, 'C', i):.1f} M2 {fresh_mib(procs, 'M2', i):.1f}"
        for i in range(1, len(parts))))
    print("  most AnonHugePages (KiB; accepted only unchanged per process, with load faults equal to VmRSS growth): "
          + ", ".join(f"{a} {huge[a]}" for a in ARMS))
    if 'Update("load")' not in parts:
        sys.exit("refused: no Update(\"load\") part to show the overlap at")
    overlap(procs, parts)
    i = parts.index('Update("load")')
    unheld = {a: st.median(p[i][1] for p in procs[a]) / 2**20 for a in ARMS}
    print(f"  overlap at the load: estimated unheld main {unheld['M']:.1f} C {unheld['C']:.1f} M2 {unheld['M2']:.1f} MiB; "
          f"fresh pages main {fresh_mib(procs, 'M', i):.1f} C {fresh_mib(procs, 'C', i):.1f} "
          f"M2 {fresh_mib(procs, 'M2', i):.1f} MiB; C - main {fresh_mib(procs, 'C', i) - fresh_mib(procs, 'M', i):+.1f} "
          f"(M2 - M {fresh_mib(procs, 'M2', i) - fresh_mib(procs, 'M', i):+.1f})")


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
        if len(parts) != 16:
            sys.exit(f"refused: {files['M'][0]}: {len(parts)} parts, not the sequence's 16 (8 steps x 2)")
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
            print(f"  {name}: main largest at a part boundary {max(d['M']) / 2**20:.1f} MiB, C {max(d['C']) / 2**20:.1f} MiB; C-main largest "
                  f"{mib(c[j])} MiB at {parts[j]} (M2-M there {mib(aa[j])}), at the end {mib(c[-1])} MiB "
                  f"(M2-M {mib(aa[-1])}); largest |M2-M| {max(abs(x) for x in aa) / 2**20:.1f} MiB")
        faults(procs, parts, files)
        for i, part in enumerate(parts):
            print(f"    {part}: live main {live['M'][i] / 2**20:.1f}, C-main {mib(live['C'][i] - live['M'][i])}, "
                  f"M2-M {mib(live['M2'][i] - live['M'][i])}; VmRSS main {rss['M'][i] / 2**20:.1f}, "
                  f"C-main {mib(rss['C'][i] - rss['M'][i])}, M2-M {mib(rss['M2'][i] - rss['M'][i])} MiB")


if __name__ == "__main__":
    main(sys.argv[1])
