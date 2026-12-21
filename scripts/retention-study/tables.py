#!/usr/bin/env python3
"""The count tables of the automatic retention study, from run.py's runs.txt.

usage: python3 -I scripts/retention-study/tables.py <runs.txt> [--against <recorded runs.txt>]

Prints the tables. With --against, also compares each run with the recorded one of the same settings: the work
counts must be equal and the instructions within 1%; cycles are not
compared. Exits 1 when one differs or is missing. On another
processor more may differ: libc picks its copy and fill routines by CPU,
which moves instruction counts without any change to the code measured.
"""

import argparse
import sys
from pathlib import Path
from statistics import median

LIMIT = 0.01
WORK_FROM = "rows_shown"
SETTINGS = ("app", "tree", "key", "mode", "skip", "event", "round")


def fields(words, where):
    got = {}
    for word in words:
        name, equals, value = word.partition("=")
        if not equals or name in got:
            sys.exit(f"{where}: {word!r} is not a new name=value field")
        got[name] = value
    return got


def read(path):
    """[(settings, what the binary printed)] of a runs.txt."""
    out = []
    for at, line in enumerate(Path(path).read_text().splitlines(), 1):
        where = f"{path}:{at}"
        left, bar, right = line.partition(" | ")
        if not bar:
            sys.exit(f"{where}: no ' | ' between the settings and the output")
        settings = fields(left.split(), where)
        if tuple(settings) != SETTINGS:
            sys.exit(f"{where}: settings {tuple(settings)}, expected {SETTINGS}")
        name, *words = right.split()
        if name != "microbench":
            sys.exit(f"{where}: unexpected output {name!r}")
        out.append((settings, fields(words, where)))
    if not out:
        sys.exit(f"{path}: empty")
    return out


def keyed(runs):
    """{identity: (settings, printed)}; the identity leaves out what was measured."""
    got = {}
    for settings, printed in runs:
        identity = (*settings.values(), printed["scenario"], printed["orders"], printed["runs"])
        if identity in got:
            sys.exit(f"two runs of {identity}")
        got[identity] = (settings, printed)
    return got


def work(printed):
    names = list(printed)
    return {n: printed[n] for n in names[names.index(WORK_FROM):]}


def instructions(printed):
    return int(printed["instructions_median"])


def differences(new, recorded):
    new, recorded = keyed(new), keyed(recorded)
    lines = [f"not in the recorded runs: {i}" for i in new.keys() - recorded.keys()]
    lines += [f"missing: {i}" for i in recorded.keys() - new.keys()]
    for identity in sorted(new.keys() & recorded.keys()):
        (s, p), (_, rp) = new[identity], recorded[identity]
        if work(p) != work(rp):
            lines.append(f"work differs: {identity}: {work(p)}, recorded {work(rp)}")
        if s["event"] != "cycles":
            change = instructions(p) / instructions(rp) - 1
            if abs(change) > LIMIT:
                lines.append(f"instructions {change:+.2%}: {identity}")
    return lines


def millions(n):
    return f"{n / 1e6:.2f} M"


def table(header, rows):
    print("| " + " | ".join(header) + " |\n|" + "---|" * len(header))
    for row in rows:
        print("| " + " | ".join(row) + " |")
    print()


def tables(runs):
    counts = {}
    for s, p in runs:
        at = (s["tree"], p["scenario"], s["key"], s["mode"], s["skip"], int(p["orders"]), s["event"])
        counts.setdefault(at, []).append(int(p["instructions_median"]))
    sizes = sorted({at[5] for at in counts})

    def count(tree, scenario, key="z", mode="-", skip="-", orders=None, event="instructions"):
        return counts.get((tree, scenario, key, mode, skip, orders, event))

    print("Instructions of one update by orders shown before (typing) or after (clearing):\n")
    kinds = [("main", "search-type", "-"), ("pr756", "search-type", "-"), ("main", "search-clear", "-"),
             ("pr756", "search-clear", "-"), ("pr756", "search-type", "drain")]
    rows = []
    for tree, scenario, mode in kinds:
        got = [count(tree, scenario, mode=mode, orders=n)[0] for n in sizes]
        slope = f"{(got[-1] - got[0]) / (sizes[-1] - sizes[0]) / 1000:.1f} k" if len(sizes) > 1 else "-"
        rows.append((tree, "drain after typing z" if mode == "drain" else {"search-type": "type z", "search-clear": "clear z"}[scenario], *map(millions, got), slope))
    table(("tree", "update", *(f"{n:,}" for n in sizes), "an order"), rows)

    at = next(o for _, _, _, _, skip, o, _ in counts if skip != "-")
    print(f"Key n, {at:,} orders:\n")
    table(("tree", "type n", "clear n"), [(t, *(millions(count(t, s, key="n", orders=at)[0]) for s in ("search-type", "search-clear"))) for t in ("main", "pr756")])

    print(f"Removal passes skipped, pr756, type z, {at:,} orders (cycles: median of the rounds, and each round's difference):\n")
    base, base_cycles = count("pr756", "search-type", orders=at)[0], count("pr756", "search-type", orders=at, event="cycles")
    rows = [("nothing", millions(base), "", millions(median(base_cycles)), "")]
    for skip in dict.fromkeys(k[4] for k in counts if k[4] != "-"):
        got, cycles = count("pr756", "search-type", skip=skip, orders=at)[0], count("pr756", "search-type", skip=skip, orders=at, event="cycles")
        rows.append((skip, millions(got), f"{(got - base) / 1e6:+.1f} M", millions(median(cycles)), " / ".join(f"{(c - b) / 1e6:+.1f}" for c, b in zip(cycles, base_cycles))))
    table(("skipped", "instructions", "difference", "cycles", "difference by round, M"), rows)

    print(f"Clearing z before and after the held work is dropped, pr756, {at:,} orders:\n")
    rows = []
    for name, mode in (("after the drain", "-"), ("before it", "undrained")):
        cycles = count("pr756", "search-clear", mode=mode, orders=at, event="cycles")
        rows.append((name, millions(count("pr756", "search-clear", mode=mode, orders=at)[0]), " / ".join(f"{c / 1e6:.0f}" for c in cycles)))
    table(("clear", "instructions", "cycles by round, M"), rows)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("runs")
    parser.add_argument("--against")
    args = parser.parse_args()
    runs = read(args.runs)
    tables(runs)
    if args.against:
        lines = differences(runs, read(args.against))
        print("\n".join(lines) or f"same: {len(runs)} runs reproduce {args.against}")
        sys.exit(1 if lines else 0)


if __name__ == "__main__":
    main()
