#!/usr/bin/env python3
"""The timed tables of the automatic retention study, from its archived samples.

usage: python3 -I scripts/retention-study/timed.py <record dir> rivals|builds

Reads <record dir>/<name>-reports.csv and <name>-iterations.csv. The rules
were fixed before the sessions ran:
- a response is input to commit plus the report's median GPU time;
- a report is scored when its `strict` state is clean, and then whole;
- a session is one pass, the median over its scored reports;
- two builds differ when the ranges of their passes do not overlap and
  their medians differ by more than the larger range; the difference is
  definitive with at least 4 passes a side.
"""

import csv
import sys
from pathlib import Path
from statistics import median

SUBJECT = {"rivals": "vapors-4862c3b5", "builds": "vapors-bef198ec"}
STATES = {"clean", "disturbed", "invalid"}
ENOUGH = 4


def rows(path, header):
    with path.open(newline="") as f:
        read = csv.DictReader(f)
        if read.fieldnames != header.split(","):
            sys.exit(f"{path}:1: columns {read.fieldnames}, expected {header}")
        return list(read)


def passes(record, name):
    """{(framework, key, operation): [one value a session]}"""
    reports = rows(record / f"{name}-reports.csv", "session,block,framework,key,report,strict,per_iteration,iterations_kept")
    iterations = rows(record / f"{name}-iterations.csv", "session,report,iteration,gpu_ms,type_1,clear_1,type_2,clear_2,type_3,clear_3")
    of = {}
    for it in iterations:
        of.setdefault((it["session"], it["report"]), []).append(it)
    sessions = {}
    for at, r in enumerate(reports, 2):
        if r["strict"] not in STATES:
            sys.exit(f"{record / name}-reports.csv:{at}: unknown state {r['strict']!r}")
        if r["strict"] != "clean":
            continue
        kept = of.get((r["session"], r["report"]))
        if not kept:
            sys.exit(f"{record / name}-reports.csv:{at}: a clean report with no line in {name}-iterations.csv")
        gpu = median(float(it["gpu_ms"]) for it in kept)
        for operation, column in (("typing", "type"), ("clearing", "clear")):
            commits = [float(it[f"{column}_{n}"]) for it in kept for n in (1, 2, 3)]
            sessions.setdefault((r["framework"], r["key"], operation), {}).setdefault(r["session"], []).append(median(commits) + gpu)
    return {which: [median(v) for v in per.values()] for which, per in sessions.items()}


def verdict(a, b):
    """How a's passes stand to b's."""
    if min(len(a), len(b)) < 2:
        return "not judged"
    apart = min(a) > max(b) or max(a) < min(b)
    difference = median(a) - median(b)
    if not apart or abs(difference) <= max(max(a) - min(a), max(b) - min(b)):
        return "in the noise"
    word = "slower" if difference > 0 else "faster"
    return word if min(len(a), len(b)) >= ENOUGH else f"{word} (under 4 sessions)"


def shown(v):
    return f"{median(v):.2f} ({min(v):.2f} to {max(v):.2f}), n={len(v)}"


def main():
    if len(sys.argv) != 3 or sys.argv[2] not in SUBJECT:
        sys.exit("usage: " + __doc__.split("usage: ")[1].splitlines()[0])
    subject = SUBJECT[sys.argv[2]]
    got = passes(Path(sys.argv[1]), sys.argv[2])
    others = sorted({f for f, _, _ in got} - {subject})
    print(f"| key | operation | against | {subject} ms | the other ms | {subject} is |\n|---|---|---|---|---|---|")
    for key in ("z", "n"):
        for operation in ("typing", "clearing"):
            ours = got[subject, key, operation]
            for other in others:
                theirs = got[other, key, operation]
                print(f"| {key} | {operation} | {other} | {shown(ours)} | {shown(theirs)} | {verdict(ours, theirs)} |")


if __name__ == "__main__":
    main()
