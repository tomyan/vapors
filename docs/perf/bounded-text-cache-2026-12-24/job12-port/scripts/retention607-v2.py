"""E629 analysis v2 (lead: option C; coordinator decisions E629-D), the reading of a memory run of the E605 harness,
frozen separately from r10. Usage: retention607.py BYTES_DIR

Input: 30 files, {M,M2,P}-competing-cycles-{1..10}.txt, each an E613T attestation line (huge pages off) and then 194
E605B lines (Start, 12 cycles of 8 steps as Update and Release, Teardown). Any other shape is refused, naming the
file and line.

PRIMARY, tracked retention from live bytes (pass or fail). Live is the harness's counting allocator (stats_alloc
0.1.10 as the global allocator): bytes requested through Rust's allocator, realloc by its size change. It excludes
glibc's chunk overhead and kept free memory, file mappings (fontique maps system font files) and stacks; the binary
links only libc, libm and libgcc_s and runs one thread (V2-DESIGN.md section 1). The reference at a point is main's
modal live value over its 20 processes (M and M2); with no mode held by a majority there, P1 and P4 are unresolved.
  P1 pin: every P process at every clear: P live - main mode = PIN within LIVE_TOL.
  P2 consistency: every P process within LIVE_TOL of P's median at every clear and at the teardown.
  P3 growth (E629-G): every P process's growth from clear 2 (live at clear c - live at clear 2, c = 3..12) equals
     main's modal growth there within LIVE_TOL; and main's modal growth from clear 2 to clear 12 is at most
     MAIN_GROWTH_CAP, so a large leak shared by both arms still fails. Jobs 12c and 12d: every process of every arm
     grows by the same +1,060 B (+10 B a cycle, +330 B at cycle 4, +650 B at cycle 8: a container doubling its
     capacity plus 10 B a cycle), identical in P and main; its source is not yet known (printed, no exit change).
  P4 teardown: every P process: teardown live - main's teardown mode within LIVE_TOL.
  P5 budget: P's unheld at every part at most TEXT_CAP; from each hiding update (Update("zqxjv-c")) to the next
     clear at most HIDDEN_TARGET and never rising; at every clear the same in every P process and cycle.
Main processes off the mode are listed (an A/A observation) and do not change the exit.

SECONDARY, VmRSS, [heap] and peak (flags only, never pass or fail). Per metric (net VmRSS = VmRSS less
AnonHugePages, [heap], at the last clear and the teardown; peak VmRSS over the run): G = the largest |M_i - M2_j|
over all A/A pairs in this run. The statistic, the same for both: P's median minus main's (M and M2) median, and M2's
median minus M's. Above G: flag (unexplained excess); a deficit is printed, not flagged. M2's median minus M's
cannot exceed G (a median difference is never larger than the largest pair difference), so that comparison never
flags; it is printed. Sustained growth: any
process of any arm whose net VmRSS or [heap] rises over the clears 2 to 12 by more than GROWTH_KIB in increments
under STEP_KIB (the one-time glibc step, 2 MiB or more, left out): flag. Fault accounting breaches are printed.

Exit: 0 primary pass and no flag; 1 a primary failure or a refusal; 3 primary unresolved, or any flag
("investigate"). Nothing is waived. A pass shows bounded variation in what was measured, never that nothing leaks.
"""
import re
import statistics as st
import sys
from collections import Counter
from pathlib import Path

ARMS, ROUNDS, CYCLES = ("M", "M2", "P"), 10, 12
STEPS = ("zqxjv", "update", "load", "load-update", "hold", "trim", "drop", "clear")
PIN = 518_981  # P - main live at every clear (jobs 12 to 12d; the PR's text budget state)
LIVE_TOL = 1024  # E629-D (1)
TEXT_CAP, HIDDEN_TARGET = 64 << 20, 16 << 20  # C's cap and D's shrink-only target, bytes
STEP_KIB, GROWTH_KIB = 2048, 64
MAIN_GROWTH_CAP = 4096  # E629-G (b): main's modal live growth from clear 2 to clear 12, bytes (observed +1,060 B)
LINE = re.compile(r"E605B sequence=competing-cycles part=(\S+) unheld=(none|\d+) live=(-?\d+) rss_kib=(\d+) "
                  r"minflt=(\d+) anon_huge_kib=(\d+) heap_kib=(\d+)$")
ATTEST = re.compile(r"E613T pid=\d+ pr_get_thp_disable=1$")
PARTS = ["Start"] + [f'{k}("{s}-{c}")' for c in range(1, CYCLES + 1) for s in STEPS for k in ("Update", "Release")] \
    + ["Teardown"]
UNHELD, LIVE, RSS, FAULTS, HUGE, HEAP = range(6)


def refuse(message):
    sys.exit(f"refused: {message}")


def index(name):
    return PARTS.index(name)


def clear(cycle):
    return index(f'Release("clear-{cycle}")')


# input -----------------------------------------------------------------------------------------------------------


def load(directory):
    want = {f"{arm}-competing-cycles-{k}.txt" for arm in ARMS for k in range(1, ROUNDS + 1)}
    found = {p.name for p in directory.glob("*.txt")}
    if found != want:
        refuse(f"{directory}: files {sorted(found ^ want)[:4]} differ from the 30 expected")
    return {arm: [rows(directory / f"{arm}-competing-cycles-{k}.txt", arm) for k in range(1, ROUNDS + 1)]
            for arm in ARMS}


def rows(path, arm):
    lines = path.read_text().splitlines()
    if len(lines) != len(PARTS) + 1 or not ATTEST.match(lines[0]):
        refuse(f"{path}:1: not an E613T attestation (huge pages off) followed by {len(PARTS)} E605B lines")
    return [row(path, n, arm, name, text) for n, (name, text) in enumerate(zip(PARTS, lines[1:]), 2)]


def row(path, n, arm, name, text):
    m = LINE.match(text)
    if not m or m[1] != name:
        refuse(f"{path}:{n}: not the E605B line for {name}")
    if (m[2] != "none") != (arm == "P" and name != "Teardown"):
        refuse(f"{path}:{n}: unheld={m[2]}: a number only on P's parts before the teardown")
    if int(m[6]) != 0:
        refuse(f"{path}:{n}: AnonHugePages {m[6]} KiB with huge pages attested off")
    return (None if m[2] == "none" else int(m[2]), *(int(m[i]) for i in range(3, 8)))


# primary ---------------------------------------------------------------------------------------------------------


def main_mode(procs, i):
    """Main's modal live at line i, or None when no value is held by a majority of main's processes."""
    values = [r[i][LIVE] for arm in ("M", "M2") for r in procs[arm]]
    value, count = Counter(values).most_common(1)[0]
    return value if count * 2 > len(values) else None


def off_mode(procs):
    points = [clear(c) for c in range(1, CYCLES + 1)] + [len(PARTS) - 1]
    found = []
    for i in points:
        mode = main_mode(procs, i)
        found += [f"{arm}{k + 1} at {PARTS[i]}: {r[i][LIVE] - mode:+d} B" for arm in ("M", "M2")
                  for k, r in enumerate(procs[arm]) if mode is not None and abs(r[i][LIVE] - mode) > LIVE_TOL]
    return found


def check_pin(procs):
    failed, unresolved = [], []
    for c in range(1, CYCLES + 1):
        mode = main_mode(procs, clear(c))
        if mode is None:
            unresolved.append(f"clear {c}: no main mode")
            continue
        failed += [f"P{k + 1} clear {c}: {r[clear(c)][LIVE] - mode} B" for k, r in enumerate(procs["P"])
                   if abs(r[clear(c)][LIVE] - mode - PIN) > LIVE_TOL]
    return failed, unresolved


def check_consistency(procs):
    failed = []
    for i in [clear(c) for c in range(1, CYCLES + 1)] + [len(PARTS) - 1]:
        median = st.median(r[i][LIVE] for r in procs["P"])
        failed += [f"P{k + 1} {PARTS[i]}: {r[i][LIVE] - median:+.0f} B from P's median"
                   for k, r in enumerate(procs["P"]) if abs(r[i][LIVE] - median) > LIVE_TOL]
    return failed, []


def main_growth(procs):
    """Main's modal live growth from clear 2 at clears 3..12, None where a mode is missing."""
    base = main_mode(procs, clear(2))
    modes = [main_mode(procs, clear(c)) for c in range(3, CYCLES + 1)]
    return [None if base is None or m is None else m - base for m in modes]


def check_growth(procs):
    growth = main_growth(procs)
    print(f"  main's modal live growth from clear 2 at clears 3 to 12 (B; shared by both arms where P3 passes): "
          f"{growth}")
    unresolved = [f"clear {c}: no main mode" for c, g in zip(range(3, CYCLES + 1), growth) if g is None]
    failed = [f"main's modal growth from clear 2 to clear 12 is {growth[-1]:+d} B, over {MAIN_GROWTH_CAP} B"
              for _ in [0] if growth[-1] is not None and growth[-1] > MAIN_GROWTH_CAP]
    failed += [f"P{k + 1} clear {c}: growth {r[clear(c)][LIVE] - r[clear(2)][LIVE]:+d} B against main's {g:+d} B"
               for k, r in enumerate(procs["P"]) for c, g in zip(range(3, CYCLES + 1), growth)
               if g is not None and abs(r[clear(c)][LIVE] - r[clear(2)][LIVE] - g) > LIVE_TOL]
    return failed, unresolved


def check_teardown(procs):
    td = len(PARTS) - 1
    mode = main_mode(procs, td)
    if mode is None:
        return [], ["teardown: no main mode"]
    return [f"P{k + 1}: {r[td][LIVE] - mode:+d} B" for k, r in enumerate(procs["P"])
            if abs(r[td][LIVE] - mode) > LIVE_TOL], []


def check_budget(procs):
    failed = []
    for k, r in enumerate(procs["P"]):
        failed += [f"P{k + 1} {PARTS[i]}: unheld {r[i][UNHELD]} B over the 64 MiB cap"
                   for i in range(len(PARTS) - 1) if r[i][UNHELD] > TEXT_CAP]
        failed += hidden_breaches(k, r)
    at_clears = {r[i][UNHELD] for r in procs["P"] for c in range(1, CYCLES + 1)
                 for i in (index(f'Update("clear-{c}")'), clear(c))}
    if len(at_clears) != 1:
        failed.append(f"unheld at the clears differs: {sorted(at_clears)[:4]}")
    return failed, []


def hidden_breaches(k, r):
    """From each hiding update to the next clear: at most HIDDEN_TARGET, never rising."""
    found = []
    for c in range(1, CYCLES + 1):
        span = range(index(f'Update("zqxjv-{c}")'), index(f'Update("clear-{c}")'))
        found += [f"P{k + 1} {PARTS[i]}: unheld {r[i][UNHELD]} B over the 16 MiB target" for i in span
                  if r[i][UNHELD] > HIDDEN_TARGET]
        found += [f"P{k + 1} {PARTS[i]}: unheld rose to {r[i][UNHELD]} B" for i in span
                  if i > span.start and r[i][UNHELD] > r[i - 1][UNHELD]]
    return found


PRIMARY = (("P1 pin", check_pin), ("P2 consistency", check_consistency), ("P3 growth", check_growth),
           ("P4 teardown", check_teardown), ("P5 budget", check_budget))


def primary(procs):
    verdict = "pass"
    print(f"PRIMARY (live bytes; LIVE_TOL {LIVE_TOL} B, pin {PIN} B)")
    print_live(procs)
    for name, check in PRIMARY:
        failed, unresolved = check(procs)
        here = "fail" if failed else "unresolved" if unresolved else "pass"
        print(f"  {name}: {here}")
        for line in failed + unresolved:
            print(f"    {line}")
        verdict = worse(verdict, here)
    for line in off_mode(procs):
        print(f"  main off its live mode (reported; exit unchanged): {line}")
    return verdict


def print_live(procs):
    td = len(PARTS) - 1
    pm = [st.median(r[clear(c)][LIVE] for r in procs["P"]) - (main_mode(procs, clear(c)) or 0)
          for c in range(1, CYCLES + 1)]
    print(f"  P median - main mode at the clears (B): {[int(v) for v in pm]}")
    print(f"  teardown: P median - main mode {int(st.median(r[td][LIVE] for r in procs['P'])) - (main_mode(procs, td) or 0)}"
          f" B; P unheld at clear 1 {procs['P'][0][clear(1)][UNHELD]} B")


# secondary -------------------------------------------------------------------------------------------------------


def net(r):
    return r[RSS] - r[HUGE]


def metrics():
    last, td = clear(CYCLES), len(PARTS) - 1
    return (("net VmRSS at the last clear", lambda rs: net(rs[last])), ("net VmRSS at the teardown",
            lambda rs: net(rs[td])), ("[heap] at the last clear", lambda rs: rs[last][HEAP]),
            ("[heap] at the teardown", lambda rs: rs[td][HEAP]), ("peak VmRSS", lambda rs: max(r[RSS] for r in rs)))


def guard(procs):
    flags = []
    for name, value in metrics():
        arm = {a: [value(rs) for rs in procs[a]] for a in ARMS}
        g = max(abs(x - y) for x in arm["M"] for y in arm["M2"])
        for label, stat in (("P - main", st.median(arm["P"]) - st.median(arm["M"] + arm["M2"])),
                            ("M2 - M", st.median(arm["M2"]) - st.median(arm["M"]))):
            flag = stat > g
            print(f"  {name}: {label} {stat:+.0f} KiB, G {g} KiB: "
                  f"{'FLAG: unexplained excess' if flag else 'deficit, printed' if stat < 0 else 'within'}")
            flags += [f"{name}: {label}"] if flag else []
    return flags


def growth_flags(procs):
    flags = []
    for arm in ARMS:
        for k, rs in enumerate(procs[arm]):
            for name, value in (("net VmRSS", net), ("[heap]", lambda r: r[HEAP])):
                series = [value(rs[clear(c)]) for c in range(2, CYCLES + 1)]
                rise = sum(b - a for a, b in zip(series, series[1:]) if 0 < b - a < STEP_KIB)
                flags += [f"{arm}{k + 1} {name}: +{rise} KiB over clears 2 to 12, steps out"] if rise > GROWTH_KIB \
                    else []
    return flags


def fault_breaches(procs):
    count = Counter()
    for arm in ARMS:
        for rs in procs[arm]:
            count[arm] += sum(1 for a, b in zip(rs, rs[1:]) if (b[FAULTS] - a[FAULTS]) * 4 - max(b[RSS] - a[RSS], 0) > 8)
    return dict(count)


def secondary(procs):
    print("SECONDARY (VmRSS, [heap], peak; flags only)")
    flags = guard(procs) + growth_flags(procs)
    for line in growth_flags(procs):
        print(f"  FLAG sustained growth: {line}")
    print(f"  steps with faults over VmRSS growth by more than 8 KiB (printed): {fault_breaches(procs)}")
    return flags


# verdict ---------------------------------------------------------------------------------------------------------


def worse(a, b):
    order = ("pass", "unresolved", "fail")
    return max(a, b, key=order.index)


def main(args):
    if len(args) != 1:
        refuse("usage: retention607.py BYTES_DIR")
    procs = load(Path(args[0]))
    verdict = primary(procs)
    flags = secondary(procs)
    code = 1 if verdict == "fail" else 3 if verdict == "unresolved" or flags else 0
    print(f"verdict: primary {verdict}; secondary {len(flags)} flag(s); exit {code}"
          f"{' (investigate)' if code == 3 else ''}")
    sys.exit(code)


if __name__ == "__main__":
    main(sys.argv[1:])
