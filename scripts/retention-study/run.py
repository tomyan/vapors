#!/usr/bin/env python3
"""Runs the automatic retention study's counts (docs/perf/automatic-retention-2026-12-21.md).

usage: scripts/retention-study/run.py <new or empty dir> [--core N] [--quick]

Builds vapors-microbench (crates/perf/src/microbench_main.rs, the
binary behind `cargo xtask microbench`) with the judged profile from two
public commits and counts the search scenarios on them:
- main: bef198ec, with crates/gui-bench-app of the commit below, which
  has the search scenarios main lacks;
- pr756: d39142ce, the head of pull request 756, bef198ec plus the
  vacating of freed boxes;
- controls: pr756 with controls.patch, which skips removal passes on
  request. Its checks cost instructions even when nothing is skipped, so
  the skips are compared with this build unskipped.
All get measure.patch (which key, which event, the drain).
Sources are `git archive`s under <dir>, so no worktree is left behind.

Each run is one line of <dir>/runs.txt: its settings, then what the
binary printed. tables.py reads it. A step that fails stops the run,
naming the command. Counts are of user-space instructions, so they do not
move with load; cycles do, and are read as a guide only. Run it with
nothing else building. Needs Linux perf events, git and cargo. --quick:
1,000 orders and 3 runs, to see that everything works.
"""

import argparse
import hashlib
import os
import platform
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
MAIN = "bef198ecb8d272876c4b48a09948abd485cc6f9c"
PR756 = "d39142cefa825df73bbcf9bcc6d74e71d8e2e4dc"
SIZES = (1000, 3000, 10000)
# Instructions spread by a few tenths of a percent inside a process, with a
# rare run further off, which a median of 5 leaves out (the study's setup
# table). Cycles move with load, so they get more runs and 3 rounds.
RUNS = {"instructions": 5, "cycles": 7}
CYCLE_ROUNDS = 3
SKIPS = ("vacate", "paint", "dom", "owner", "paint,dom,owner")
# Deadlines in seconds. A process of all five scenarios, 17 runs each,
# took at most 41 s at 3,000 orders (docs/perf/microbench.md). One scenario
# at 10,000 orders is less work, so 600 leaves room for a loaded machine. A cold judged
# build took 211 s there; 3600 allows for a slower machine and no cache.
RUN_DEADLINE, BUILD_DEADLINE, GIT_DEADLINE = 600, 3600, 600


def stop(why):
    sys.exit(f"retention-study: {why}")


def call(command, deadline, cwd=None, env=None, stdin=None):
    """Runs a command to its end; its stdout and stderr. Anything but exit 0 stops the run."""
    shown = " ".join(map(str, command))
    try:
        done = subprocess.run(command, cwd=cwd, env=env, input=stdin, capture_output=True, timeout=deadline)
    except subprocess.TimeoutExpired:
        stop(f"over its {deadline} s deadline: {shown} (in {cwd or os.getcwd()})")
    except FileNotFoundError as error:
        stop(f"{error.filename} not found, needed for: {shown}")
    if done.returncode != 0:
        tail = done.stderr.decode(errors="replace")[-3000:]
        stop(f"exit {done.returncode}: {shown} (in {cwd or os.getcwd()})\n{tail}")
    return done.stdout, done.stderr


def text(command, cwd=None):
    return call(command, GIT_DEADLINE, cwd)[0].decode().strip()


def sha256(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def new_dir(named):
    out = Path(named).resolve()
    if out.exists() and any(out.iterdir()):
        stop(f"{out} is not empty; give a new directory")
    out.mkdir(parents=True, exist_ok=True)
    return out


def cpu_model():
    for line in Path("/proc/cpuinfo").read_text().splitlines():
        if line.startswith("model name"):
            return line.split(":", 1)[1].strip()
    return "unknown"


class Record:
    """<dir>/runs.txt and <dir>/setup.txt."""

    def __init__(self, out):
        self.runs, self.setup = out / "runs.txt", out / "setup.txt"

    def note(self, name, value):
        with self.setup.open("a") as f:
            f.write(f"{name}: {value}\n")

    def machine(self):
        self.note("cpu", cpu_model())
        self.note("kernel", platform.release())
        self.note("libc", " ".join(platform.libc_ver()))

    def run(self, settings, printed):
        line = " ".join(f"{k}={v}" for k, v in settings.items()) + " | " + printed
        print(line, flush=True)
        with self.runs.open("a") as f:
            f.write(line + "\n")


def pinned(command, core):
    return command if core is None else ["taskset", "-c", str(core), *command]


def fetch(repo):
    """Makes sure both commits are here; pull request 756's is only on its own ref once its branch goes."""
    have = subprocess.run(["git", "cat-file", "-e", f"{PR756}^{{commit}}"], cwd=repo, capture_output=True, timeout=GIT_DEADLINE)
    if have.returncode != 0:
        call(["git", "fetch", "origin", MAIN, "refs/pull/756/head"], GIT_DEADLINE, repo)
    for commit in (MAIN, PR756):
        call(["git", "cat-file", "-e", f"{commit}^{{commit}}"], GIT_DEADLINE, repo)


def export(repo, commit, into, *paths):
    into.mkdir(exist_ok=True)
    archive, _ = call(["git", "archive", commit, *paths], GIT_DEADLINE, repo)
    call(["tar", "-x", "-C", str(into)], GIT_DEADLINE, stdin=archive)


def build_vapors(repo, out, record, name, patches):
    source = out / f"src-{name}"
    export(repo, MAIN if name == "main" else PR756, source)
    if name == "main":
        export(repo, PR756, source, "crates/gui-bench-app")
    for patch in patches:
        call(["patch", "-p1", "--fuzz=0", "-i", str(HERE / patch)], GIT_DEADLINE, source)
    # A target of its own: an archive's files carry the commit's date, so in a
    # shared target cargo takes the next tree's as built and links the last one's.
    target = out / f"target-{name}"
    env = {**os.environ, "CARGO_TARGET_DIR": str(target), "CARGO_INCREMENTAL": "0"}
    print(f"building {name}", flush=True)
    call(["cargo", "build", "--locked", "--profile", "judged", "-p", "vapors-perf", "--bin", "vapors-microbench"],
         BUILD_DEADLINE, source, env)
    binary = out / f"vapors-microbench-{name}"
    (target / "judged/vapors-microbench").rename(binary)
    record.note(f"rustc {name}", text(["rustc", "-V"], source))
    record.note(f"binary {name} sha256", sha256(binary))
    return binary


def refuse_equal(binaries):
    """The three trees differ, so two equal binaries mean that one was not built from its own."""
    names = {}
    for name, binary in binaries.items():
        same = names.setdefault(sha256(binary), name)
        if same != name:
            stop(f"{name} and {same} are the same binary, so {name} was not built from its own source; run again in a new directory")


def vapors_plan(sizes):
    """Every run: (tree, orders, scenario, key, mode, skip, event, round)."""
    plan = []
    for orders in sizes:
        for tree in ("main", "pr756"):
            plan += [(tree, orders, s, "z", "-", "-", "instructions", 1) for s in ("search-type", "search-clear")]
        plan.append(("pr756", orders, "search-type", "z", "drain", "-", "instructions", 1))
    at = 3000 if 3000 in sizes else sizes[0]
    for tree in ("main", "pr756"):
        plan += [(tree, at, s, "n", "-", "-", "instructions", 1) for s in ("search-type", "search-clear")]
    plan.append(("pr756", at, "search-clear", "z", "undrained", "-", "instructions", 1))
    plan += [("controls", at, "search-type", "z", "-", skip, "instructions", 1) for skip in ("-", *SKIPS)]
    for turn in range(1, CYCLE_ROUNDS + 1):
        plan += [(tree, at, "search-type", "z", "-", "-", "cycles", turn) for tree in ("main", "pr756")]
        plan += [("controls", at, "search-type", "z", "-", skip, "cycles", turn) for skip in ("-", *SKIPS)]
        plan += [("pr756", at, "search-type", "z", "drain", "-", "cycles", turn)]
        plan += [("pr756", at, "search-clear", "z", mode, "-", "cycles", turn) for mode in ("-", "undrained")]
    return plan


def run_vapors(out, core, quick):
    repo = text(["git", "rev-parse", "--show-toplevel"], HERE)
    record = Record(out)
    record.machine()
    fetch(repo)
    binaries = {
        "main": build_vapors(repo, out, record, "main", ["measure.patch"]),
        "pr756": build_vapors(repo, out, record, "pr756", ["measure.patch"]),
        "controls": build_vapors(repo, out, record, "controls", ["measure.patch", "controls.patch"]),
    }
    refuse_equal(binaries)
    record.note("main", f"{MAIN} with crates/gui-bench-app of {PR756}")
    record.note("pr756", PR756)
    record.note("controls", f"{PR756} with controls.patch")
    for tree, orders, scenario, key, mode, skip, event, turn in vapors_plan((1000,) if quick else SIZES):
        settings = {"app": "vapors", "tree": tree, "key": key, "mode": mode, "skip": skip, "event": event, "round": turn}
        env = {k: v for k, v in os.environ.items() if not k.startswith("RETENTION_")}
        env |= {"RETENTION_ONLY": scenario, "RETENTION_KEY": key, "RETENTION_EVENT": event}
        env |= {name: value for name, value in (("RETENTION_MODE", mode), ("RETENTION_SKIP", skip)) if value != "-"}
        runs = 3 if quick else RUNS[event]
        printed, _ = call(pinned([str(binaries[tree]), str(orders), str(runs)], core), RUN_DEADLINE, env=env)
        lines = printed.decode().splitlines()
        if len(lines) != 1 or f"scenario={scenario} orders={orders} runs={runs} " not in lines[0]:
            stop(f"{binaries[tree]} printed something other than {scenario} on {orders} orders: {lines}")
        record.run(settings, lines[0])


def main():
    parser = argparse.ArgumentParser(usage=__doc__.split("\n\n")[1].removeprefix("usage: "))
    parser.add_argument("dir")
    parser.add_argument("--core", type=int)
    parser.add_argument("--quick", action="store_true")
    args = parser.parse_args()
    if platform.system() != "Linux":
        stop("the counts need Linux perf events")
    out = new_dir(args.dir)
    run_vapors(out, args.core, args.quick)
    print(f"done: python3 -I {HERE / 'tables.py'} {out / 'runs.txt'}")


if __name__ == "__main__":
    main()
