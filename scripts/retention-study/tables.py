#!/usr/bin/env python3
"""The count tables of the automatic retention study, from run.py's runs.txt.

usage: python3 -I scripts/retention-study/tables.py <runs.txt> [--against <recorded runs.txt>]

Prints the tables. With --against, also compares each run with the recorded
one of the same settings: the work counts must be equal and the
instructions within 1%; cycles are not compared. When one differs or is
missing it names it, prints no table and exits 1. On another processor
more may differ: libc picks its copy and fill routines by CPU, which moves
instruction counts without any change to the code measured.
"""

import argparse
import sys
from pathlib import Path
from statistics import median

LIMIT = 0.01
WORK_FROM = "rows_shown"
CYCLE_ROUNDS = 3  # as in run.py
SKIPS = ("vacate", "paint", "dom", "owner", "paint,dom,owner")  # as in run.py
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
        if settings["skip"] not in ("-", *SKIPS):
            sys.exit(f"{where}: skip={settings['skip']} has no row here; add it to SKIPS, as in run.py")
        printed = fields(words, where)
        if not printed.get("instructions_median", "").isdigit():
            sys.exit(f"{where}: instructions_median is not a count: {printed.get('instructions_median')}")
        out.append((settings, printed))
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


class Counts:
    """The recorded medians: {round: count} of one kind of run. A run that is not there stops the program."""

    def __init__(self, runs):
        self.of = {}
        for s, p in runs:
            at = (s["tree"], p["scenario"], s["key"], s["mode"], s["skip"], int(p["orders"]), s["event"])
            self.of.setdefault(at, {})[int(s["round"])] = int(p["instructions_median"])
        self.sizes = sorted({at[5] for at in self.of})
        self.at = 3000 if 3000 in self.sizes else self.sizes[0]

    def rounds(self, tree, scenario, key="z", mode="-", skip="-", orders=None, event="instructions"):
        at = (tree, scenario, key, mode, skip, orders or self.at, event)
        wanted = set(range(1, CYCLE_ROUNDS + 1)) if event == "cycles" else {1}
        got = self.of.get(at, {})
        if set(got) != wanted:
            sys.exit(f"rounds {sorted(wanted)} of {at} are wanted and {sorted(got)} are there; run run.py again to its end")
        return [got[n] for n in sorted(got)]

    def one(self, *args, **kwargs):
        return self.rounds(*args, **kwargs)[0]


def scaling_table(counts):
    print("Instructions of one update by orders shown before (typing) or after (clearing):\n")
    sizes, rows = counts.sizes, []
    for tree, name, scenario, mode in (
        ("main", "type z", "search-type", "-"), ("pr756", "type z", "search-type", "-"),
        ("main", "clear z", "search-clear", "-"), ("pr756", "clear z", "search-clear", "-"),
        ("pr756", "drain after typing z", "search-type", "drain"),
    ):
        got = [counts.one(tree, scenario, mode=mode, orders=n) for n in sizes]
        slope = f"{(got[-1] - got[0]) / (sizes[-1] - sizes[0]) / 1000:.1f} k" if len(sizes) > 1 else "-"
        rows.append((tree, name, *map(millions, got), slope))
    table(("tree", "update", *(f"{n:,}" for n in sizes), "an order"), rows)


def key_n_table(counts):
    print(f"Key n, {counts.at:,} orders:\n")
    table(("tree", "type n", "clear n"), [
        (tree, *(millions(counts.one(tree, s, key="n")) for s in ("search-type", "search-clear")))
        for tree in ("main", "pr756")])


def skips_table(counts):
    print(f"Removal passes skipped, `controls` build, type z, {counts.at:,} orders (cycles: median of the rounds, and each round's difference):\n")
    base = counts.one("controls", "search-type")
    base_cycles = counts.rounds("controls", "search-type", event="cycles")
    rows = [("nothing", millions(base), "", millions(median(base_cycles)), "")]
    for skip in SKIPS:
        got = counts.one("controls", "search-type", skip=skip)
        cycles = counts.rounds("controls", "search-type", skip=skip, event="cycles")
        by_round = " / ".join(f"{(c - b) / 1e6:+.1f}" for c, b in zip(cycles, base_cycles))
        rows.append((skip, millions(got), f"{(got - base) / 1e6:+.1f} M", millions(median(cycles)), by_round))
    table(("skipped", "instructions", "difference", "cycles", "difference by round, M"), rows)


def drain_table(counts):
    print(f"Clearing z before and after the held work is dropped, pr756, {counts.at:,} orders:\n")
    rows = []
    for name, mode in (("after the drain", "-"), ("before it", "undrained")):
        cycles = counts.rounds("pr756", "search-clear", mode=mode, event="cycles")
        rows.append((name, millions(counts.one("pr756", "search-clear", mode=mode)), " / ".join(f"{c / 1e6:.0f}" for c in cycles)))
    table(("clear", "instructions", "cycles by round, M"), rows)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("runs")
    parser.add_argument("--against")
    args = parser.parse_args()
    runs = read(args.runs)
    keyed(runs)  # refuses a run that is there twice
    lines = differences(runs, read(args.against)) if args.against else []
    if lines:
        sys.exit("\n".join(lines))
    counts = Counts(runs)
    for show in (scaling_table, key_n_table, skips_table, drain_table):
        show(counts)
    if args.against:
        print(f"same: {len(runs)} runs reproduce {args.against}")


if __name__ == "__main__":
    main()
