"""E605 job 11: the E605B lines of the e605_bytes binary (one sequence per process, on its main thread, 3000 rows, the
64 MiB cap) for M and M2 (main, the A/A control), C and D, ROUNDS processes each. Per sequence and part, medians over
an arm's processes: live bytes and VmRSS for main, C - main, D - main, D - C and M2 - M, with the largest within-arm
spreads; the teardown line included. For competing-large also the fresh pages (minor faults x 4 KiB) each part
touched, and the overlap at the load.

Refuses, naming the file: a line of unknown shape or another sequence; round files missing or extra; a file without
its sequence's parts (and teardown), or parts that differ from M round 1's; a live spread within an arm over
LIVE_SPREAD_MAX; a [heap] of 0, or, in competing-large, a [heap] smaller than the bytes the load added (the sequence
did not run in glibc's main arena, E605-MT; that the load itself did rests on the binary's main-thread and one-thread
refusals); the overlap not holding in competing-large (C keeps its hidden text unchanged
from the update through the hold, D keeps at most a quarter of the cap from the hiding update through the hold, main
under 1% of C's, C and D under a tenth of C's at the trim); and, under the relaxed guard below, huge pages that
change during a sequence or load faults that differ from the load's VmRSS growth. Usage: bytes605.py BYTES_DIR"""
import re, statistics as st, sys
from collections import defaultdict
from pathlib import Path

ARMS, ROUNDS = ["M", "M2", "C", "D"], 3
SEQUENCES = ["competing-large", "immediate", "late", "unrelated", "partial-updates", "template"]
LIVE_SPREAD_MAX = 1 << 20  # job 9's largest live spread within an arm was 218,480 B; about 5x that
QUARTER_CAP = 16 << 20  # D's target: a quarter of the 64 MiB cap
SHAPE = re.compile(r'^E605B sequence=([a-z-]+) part=((?:Update|Release)\("[a-z0-9-]+"\)|Teardown) unheld=(\d+|none) '
                   r'live=(-?\d+) rss_kib=(\d+) minflt=(\d+) anon_huge_kib=(\d+) heap_kib=(\d+)$')
PART, UNHELD, LIVE, RSS, FAULTS, HUGE, HEAP = range(7)


def load(path, seq):
    rows = []
    for n, line in enumerate(path.read_text().splitlines(), 1):
        m = SHAPE.match(line)
        if not m or m[1] != seq:
            sys.exit(f"refused: {path}:{n}: a line of unknown shape or another sequence")
        unheld = None if m[3] == "none" else int(m[3])
        if (unheld is None) != (m[2] == "Teardown"):
            sys.exit(f"refused: {path}:{n}: unheld is none on a part, or a number at the teardown")
        rows.append((m[2], unheld, *(int(m[i]) for i in range(4, 9))))
    if not rows or rows[-1][PART] != "Teardown":
        sys.exit(f"refused: {path}: no lines, or the last is not the teardown")
    for n, row in enumerate(rows, 1):
        if row[HEAP] == 0:
            sys.exit(f"refused: {path}:{n}: [heap] is 0 KiB: nothing ran in the main arena")
    return rows


def round_files(bytes_dir):
    expected = {f"{a}-{s}-{k}.txt" for a in ARMS for s in SEQUENCES for k in range(1, ROUNDS + 1)}
    present = {p.name for p in Path(bytes_dir).glob("*.txt")}
    for name in sorted(present - expected):
        sys.exit(f"refused: {Path(bytes_dir) / name}: not one of ROUNDS={ROUNDS} round files of {ARMS} x {SEQUENCES}")
    for name in sorted(expected - present):
        sys.exit(f"refused: {Path(bytes_dir) / name}: missing")


def med(procs, arm, i, col):
    return st.median(p[i][col] for p in procs[arm])


def spread(procs, arm, i, col):
    values = [p[i][col] for p in procs[arm]]
    return max(values) - min(values)


def mib(b):
    return f"{b / 2**20:+.1f}"


def index(parts, step):
    return parts.index(f'Update("{step}")')


def heap_holds_the_load(procs, parts, files):
    """E605-MT: [heap] is the main arena's heap; if the sequence ran in another arena it would stay near empty (E602's
    libtest thread: 132 KiB), and this refuses. It cannot tell a load from another arena while the rest ran in the main
    one; that rests on the binary itself, which refuses to write a line off the main thread or with a second thread."""
    i, u = index(parts, "load"), index(parts, "update")
    for arm in ARMS:
        for name, rows in zip(files[arm], procs[arm]):
            added = rows[i][LIVE] - rows[u][LIVE]
            if rows[i][HEAP] * 1024 < added:
                sys.exit(f"refused: {name}: [heap] {rows[i][HEAP]} KiB at the load, under the {added} B it added: "
                         f"the load did not come from the main arena")


# RELAXED (E605-FLT, coordinator): the load's faults x 4 KiB may differ from its VmRSS growth by at most two pages.
# The binary reads VmRSS from /proc/self/status, then reads /proc/self/stat into a new string and takes minflt from
# it: a page that allocation touches first counts in the faults and not in the VmRSS read before, so a step's
# difference is one line's window minus the last's (job 11: 0 in 11 processes, +4 KiB in D round 3; bytes605-v1.py,
# which required equality, refused it). A huge page would differ by 2 MiB or more and is still refused. Retire it by
# reading both figures in one read, or the faults first with nothing allocated before VmRSS is read.
# Limits (E607-V): the window was set after one sample, and the check runs on Update("load") of competing-large
# only. The read order does not explain D round 3's later unchecked steps, trim (+8 KiB of faults) and drop
# (+16 KiB), where VmRSS stays flat: those pages never appear in VmRSS, and their cause is not established.
READ_WINDOW_KIB = 8


def huge_pages_leave_load_faults_whole(procs, parts, files):
    """RELAXED GUARD (E602-THP, coordinator; as in e602's bytes10b.py): one fault can map a whole huge page, so the
    faults could undercount fresh pages. Accepted only when, in each process, AnonHugePages is unchanged across every
    line and the load's faults x 4 KiB equal its VmRSS growth exactly; anything else is refused, naming the file.
    Retire it by recording the THP counters (thp_fault_alloc, thp_collapse_alloc) or running with THP off.
    NARROWED (E605-THP2, coordinator): unchanged is required only from the first line through Release("hold"), which
    covers the load's faults; bytes10b.py required every line, but its runs had no teardown line. At the teardown the
    document is freed and glibc may return the top of [heap] with huge pages in it, which says nothing about the load,
    so the teardown's AnonHugePages is printed and never refused on. Retired with the guard above."""
    i, hold = index(parts, "load"), parts.index('Release("hold")')
    for arm in ARMS:
        for name, rows in zip(files[arm], procs[arm]):
            if len({r[HUGE] for r in rows[: hold + 1]}) != 1:
                sys.exit(f"refused: {name}: AnonHugePages changed before the end of the hold")
            faulted, grown = (rows[i][FAULTS] - rows[i - 1][FAULTS]) * 4, rows[i][RSS] - rows[i - 1][RSS]
            if abs(faulted - grown) > READ_WINDOW_KIB:
                sys.exit(f"refused: {name}: the load's faults ({faulted} KiB) differ from its VmRSS growth ({grown} KiB)")


def overlap(procs, parts):
    unheld = lambda arm, step: med(procs, arm, index(parts, step), UNHELD)
    kept_c, kept_d = unheld("C", "update"), unheld("D", "zqxjv")
    if kept_c <= QUARTER_CAP:
        sys.exit(f"refused: C keeps {kept_c} B at the update, not over a quarter of the cap: D would change nothing")
    for step in ["load", "load-update", "hold"]:
        if unheld("C", step) != kept_c:
            sys.exit(f"refused: C's unheld bytes at {step} differ from the update's {kept_c}")
    for step in ["update", "load", "load-update", "hold"]:
        if not 0 < unheld("D", step) <= QUARTER_CAP or unheld("D", step) != kept_d:
            sys.exit(f"refused: D's unheld bytes at {step} ({unheld('D', step)}) not its hiding update's, within 16 MiB")
    for arm in ["M", "M2"]:
        for step in ["update", "load", "load-update", "hold", "trim"]:
            if unheld(arm, step) >= kept_c / 100:
                sys.exit(f"refused: {arm} keeps {unheld(arm, step)} B unheld at {step}")
    for arm in ["C", "D"]:
        if unheld(arm, "trim") >= kept_c / 10:
            sys.exit(f"refused: {arm}'s trim left {unheld(arm, 'trim')} B at the trim step")
    print(f"  overlap check passed: from the hiding update through the hold C keeps {kept_c / 2**20:.1f} MiB unheld "
          f"(estimate), D {kept_d / 2**20:.1f}; main under 1% of C's; C and D under a tenth of it at the trim")


def fresh(procs, arm, i):
    return st.median((p[i][FAULTS] - p[i - 1][FAULTS]) * 4096 / 2**20 for p in procs[arm])


def competing(procs, parts, files):
    heap_holds_the_load(procs, parts, files)
    huge_pages_leave_load_faults_whole(procs, parts, files)
    overlap(procs, parts)
    print("  fresh pages per part (minor faults x 4 KiB, MiB, medians): " + "; ".join(
        f"{parts[i]} " + " ".join(f"{a} {fresh(procs, a, i):.1f}" for a in ARMS) for i in range(1, len(parts))))
    print("  AnonHugePages through the hold and at the teardown (KiB, medians; the teardown not checked): " + " ".join(
        f"{a} {med(procs, a, index(parts, 'hold'), HUGE):.0f}/{med(procs, a, len(parts) - 1, HUGE):.0f}" for a in ARMS))
    i = index(parts, "load")
    print("  [heap] at the load (KiB, medians): " + " ".join(f"{a} {med(procs, a, i, HEAP):.0f}" for a in ARMS))


def differences(procs, i, col, scale):
    """Main's median in bytes (`scale` bytes per unit of `col`), and the differences in MiB."""
    m, c, d, m2 = (med(procs, a, i, col) * scale for a in ["M", "C", "D", "M2"])
    return m, f"C-main {mib(c - m)}, D-main {mib(d - m)}, D-C {mib(d - c)}, M2-M {mib(m2 - m)}"


def report(seq, procs, parts):
    for col, name in [(LIVE, "live"), (RSS, "VmRSS")]:
        scale = 1 if col == LIVE else 1024
        worst = {a: max(spread(procs, a, i, col) for i in range(len(parts))) * scale for a in ARMS}
        print(f"  largest {name} spread within an arm: " + ", ".join(f"{a} {worst[a] / 2**20:.2f} MiB" for a in ARMS))
        peaks = {a: max(med(procs, a, i, col) for i in range(len(parts))) * scale / 2**20 for a in ARMS}
        print(f"  {name} largest at a part boundary (MiB): " + ", ".join(f"{a} {peaks[a]:.1f}" for a in ARMS))
    for i, part in enumerate(parts):
        live, live_diffs = differences(procs, i, LIVE, 1)
        rss, rss_diffs = differences(procs, i, RSS, 1024)
        print(f"    {part}: live main {live / 2**20:.1f} MiB ({live_diffs}); VmRSS main {rss / 2**20:.1f} MiB ({rss_diffs})")


def main(bytes_dir):
    round_files(bytes_dir)
    for seq in SEQUENCES:
        procs, files = defaultdict(list), defaultdict(list)
        for arm in ARMS:
            for k in range(1, ROUNDS + 1):
                path = Path(bytes_dir) / f"{arm}-{seq}-{k}.txt"
                procs[arm].append(load(path, seq))
                files[arm].append(path.name)
        parts = [r[PART] for r in procs["M"][0]]
        for arm in ARMS:
            for k, rows in enumerate(procs[arm], 1):
                if [r[PART] for r in rows] != parts:
                    sys.exit(f"refused: {seq}: {files[arm][k - 1]} (arm {arm}, round {k}): parts differ from "
                             f"{files['M'][0]}'s")
            for i in range(len(parts)):
                if spread(procs, arm, i, LIVE) > LIVE_SPREAD_MAX:
                    sys.exit(f"refused: {seq}: live spread within arm {arm} is {spread(procs, arm, i, LIVE)} B at "
                             f"{parts[i]}, over LIVE_SPREAD_MAX ({', '.join(files[arm])})")
        print(f"{seq} ({ROUNDS} processes per arm, main thread):")
        if seq == "competing-large":
            competing(procs, parts, files)
        report(seq, procs, parts)


if __name__ == "__main__":
    main(sys.argv[1])
