# A bounded text cache that trims hidden text at once (2026-12-24)

The text cache keeps Parley shapings and layouts between updates, so a run
that did not change is not shaped or broken again (`text_cache.rs`). On
main before this change, the cache freed every entry the last update did
not ask for at the start of the next update. A search that hides every row
of a long list therefore dropped the list's text, and clearing the search
shaped and laid out all of it again.

This study records the measurements behind the change in the pull request
that adds this file. That change keeps unheld text up to an estimated byte
budget and trims it in steps. It is for people working on Vapors. Earlier
work on the same search is in
[automatic-retention-2026-12-21.md](automatic-retention-2026-12-21.md).

## Findings

- **Keeping hidden text up to a 64 MiB estimate (revision C) takes 533M to
  562M instructions off a search that hides every row and is then cleared**,
  at 3,000 rows (job 1; `job1-c/timing-verdict.txt` lines 4, 13, 26).
  Main's A/A control on those sequences is at most 0.4 bp (lines 1, 10, 23).
- **Trimming hidden text to 16 MiB in the update whose paint hides it
  (revision D, the one this pull request carries) keeps 314M to 357M of
  that** (job 11; `job11-d/timing-verdict.txt` lines 27, 38, 53). That is
  205M to 219M instructions above C on each clear (lines 28, 39, 54).
- **While an 80 MiB allocation overlaps the hidden text, C's resident memory
  is 46.8 MiB above main's and D's 13.0 MiB** (job 11, medians of three
  processes, A/A +0.5 MiB; `job11-d/bytes-verdict.txt` line 14). The
  largest resident spread between processes of one arm there is 1.55 MiB
  (line 8).
- **After the search is cleared, D's resident memory stays 13.0 MiB above
  main's, and 12.7 MiB after the document is dropped** (lines 24, 26). The
  raw files show why: at the clear, C's `[heap]` falls from 196,824 to
  146,588 KiB as glibc trims its top, while D's stays at 163,372 KiB, about
  12 MiB above main's 151,200 KiB (`job11-d/bytes/C-competing-large-1.txt`,
  `D-competing-large-1.txt`, `M-competing-large-1.txt`, lines 14 and 15).
  The port validation (job 12, below) repeats the cycle 12 times with
  transparent huge pages off: there, after the last clear, P's VmRSS is
  612 KiB below main's and its `[heap]` 588 KiB below, with A/A guards
  of 11.8 MiB for VmRSS and 11.9 MiB for `[heap]`
  (`job12-port/bytes-verdict.txt` lines 11, 15).
- **A global 16 MiB cap on every unheld byte (revision B16) costs 563M
  instructions more than main on a page switch that comes back to a
  template** (job 3; `job3-b64-b16/timing-verdict.txt` line 67), because
  visible text is trimmed and rebuilt. D trims only text the paint stopped
  holding, and costs the same as C there (`job11-d/timing-verdict.txt`
  line 92: D − C +0.020M, A/A +0.061M on line 93).
- **On partial updates D costs the same as C** (−6.130M against −5.766M
  for C; `job11-d/timing-verdict.txt` lines 67–69).

All figures here are counted instructions (user space, the median of 9 runs
per process after 2 warm-up runs) or memory read at the end of each step:
allocator live bytes, VmRSS, minor faults, AnonHugePages and the size of
the `[heap]` mapping. None is a time.

## Which results you can check

| label | meaning |
|---|---|
| **retrospective** | jobs 1, 3, 9, 10 and 11 ran before this study was written. Their raw outputs, the analysis scripts of record and the harness each job built (as patches) are in `bounded-text-cache-2026-12-24/`; each verdict here was regenerated from those files alone |
| **port validation** | job 12, on this pull request's head and base, read by an analysis frozen before the run; raw outputs, analysis, verdict and patches in `bounded-text-cache-2026-12-24/job12-port/` |

## The rule this pull request carries

- **Budget (from C).** Each kept shaping and layout carries an estimate of
  its own bytes, fixed when it is inserted (`text_estimate.rs`). One budget,
  `TEXT_CAP_BYTES` (64 MiB), bounds the estimated bytes the paint does not
  hold, across both maps. An update's start or the first insert of an update
  that takes the maps over it trims them to three quarters of the cap, oldest
  first, among entries the last update and the current one did not ask for
  (`text_budget.rs`).
- **Shrink (from C).** A paint that shows fewer than half the texts of the
  largest paint since the last shrink trim is a shrink. The update that first
  sees it trims to the cap, and the start of the update `GRACE` (4) updates
  later frees what nothing holds.
- **Immediate trim (D).** The update whose paint hides text by that rule
  trims unheld text to a quarter of the cap (16 MiB) before it returns, so an
  allocation the app makes after that update does not have to share memory
  with it. Text the paint holds is never taken.

The estimate is a linear fit of the heap bytes a counting allocator measured
for one line of ASCII text in one font at one size (`text_estimate.rs`
names the runs). Other scripts, fonts and wrapped text were not measured.

## Method

- **Page.** The gui-bench dashboard's orders page with 3,000 rows, driven
  headlessly. Each sequence is a list of steps (a search, an idle update, a
  page switch, an allocation loaded or dropped); each step is an update and
  then the release the app's idle reclaim makes. Every sequence ends with a
  teardown that drops the document, so every arm ends in the same state and
  totals include the teardown.
- **Arms.** Each job builds its arms from one harness commit, each arm in its
  own worktree and Cargo target, differing only in the text cache's files.
  The jobs record every binary's sha256 and refuse identical binaries.
  Main runs twice (M and M2) as the A/A control.
- **Instructions.** One process per sequence and arm, pinned to one core:
  `SEQ_ONLY=<sequence> taskset -c 4 vapors-microbench 3000 9`, built with
  the judged profile. Arm order rotates by round (Latin squares).
- **Memory.** Jobs 1, 9 and 10 read live bytes and VmRSS in a release test
  binary with a counting allocator. Jobs 11 and 12 run a release example
  binary on the process's main thread instead, so allocations go to glibc's
  main arena as in the app. It refuses any line written while the process
  has a second thread. Job 11's analysis refuses unless `[heap]` holds the
  load's bytes; job 12's reads live bytes first (below). The libtest thread of jobs 9 and 10 allocated in a thread
  arena, so job 10's overlap figure is from a different arena than the app
  uses.
- **Competing allocation (jobs 10 to 12).** After the search hides every
  row and one update follows, the app loads an order history of 80 MiB in
  pages of 256 orders, about 16 KiB each (below glibc's mmap threshold, so they come
  from the heap) and holds it across C's shrink trim. Then it drops the
  history and clears the search.

## Results by job

### Job 1: C against main (retrospective)

Nine sequences; A is an earlier rule (a two-update window). C against main,
totals with teardown (`job1-c/timing-verdict.txt`):

| sequence | C − main | line |
|---|---|---|
| immediate (hide every row, clear) | −532.446M | 4 |
| late (three keys, then clear) | −532.821M | 13 |
| unrelated | −562.449M | 26 |
| churn | −0.653M | 39 |
| template | −13.345M | 80 |
| rewrap | −0.119M | 106 |

M2 − M over all sequences is +0.1 to +2.2 bp per round (lines 115–118).

### Job 3: a byte cap of 64 MiB against 16 MiB (retrospective)

B64 and B16 bound every unheld byte, visible or not. B16 trims text the
page still shows, and a page that comes back rebuilds it
(`job3-b64-b16/timing-verdict.txt`):

| sequence | B64 − main | B16 − main | lines |
|---|---|---|---|
| immediate | −527.316M | −164.728M | 4, 5 |
| churn | +0.230M | +11.721M | 42, 43 |
| template | +0.129M | +563.040M | 66, 67 |

This is why D adds a trim for hidden text only and keeps the 64 MiB cap
for the rest.

### Job 9: alternating, partial and competing sequences (retrospective)

C against main: alternating −111.008M, partial updates −4.336M, competing
−533.709M, with A/A within 0.41M (`job9-competing/timing-verdict.txt`
lines 3–4, 50–51, 71–72). The bytes verdict is that of the revised
analysis (`scripts/bytes.py`); the first analysis (`scripts/bytes-v1.py`)
refused the run on live-byte differences between processes and is kept.

### Job 10: the 80 MiB competing allocation, C against main (retrospective)

C keeps 44.2 MiB of hidden text (estimated) from the update after the
search through the hold, and 0.0 after its shrink trim
(`job10-competing-large/bytes-verdict.txt` line 7). At the load C touched
49.2 MiB of fresh pages against main's 3.7 (line 8), and its VmRSS was
45.4 MiB above main's (line 4). Instructions: C − main −32.737M (A/A
−0.001M; `timing-verdict.txt` lines 3–4). This job ran on the libtest
thread (see Method).

### Job 11: D against C and main (retrospective)

On the main thread. From the update that hides the page through the hold,
C keeps 44.2 MiB unheld and D 16.0 (`job11-d/bytes-verdict.txt` line 2).
Fresh pages at the load: main 3.3 MiB, C 48.8, D 16.1 (line 3). `[heap]`
at the load: main 151,200 KiB, C 196,848, D 163,364 (line 5).

| sequence | C − main | D − main | D − C | A/A | lines |
|---|---|---|---|---|---|
| competing-large | −32.704M | −10.081M | +22.624M | +0.029M | 3–6 |
| immediate | −532.813M | −313.772M | +219.040M | +0.031M | 26–29 |
| late | −532.946M | −313.893M | +219.053M | +0.033M | 37–40 |
| unrelated | −562.424M | −357.257M | +205.167M | +0.078M | 52–55 |
| partial-updates | −5.766M | −6.130M | −0.363M | +0.036M | 67–70 |
| template | −14.226M | −14.206M | +0.020M | +0.061M | 90–93 |

The first bytes analysis (`scripts/bytes605-v1.py`) refused the run:
in one process the load's faults (16,716 KiB) were one page above its
VmRSS growth (16,712 KiB). The analysis of record allows two pages,
because the binary reads VmRSS and then allocates a string to read the
faults. Its comment states where that reason does not reach: that
process's trim (+8 KiB) and drop (+16 KiB) steps are not explained by it.
An independent check reproduced every competing-large figure above from the
raw files.

## Port validation (job 12)

Job 12 ran job 11's competing cycle 12 times in one process: search hides
every row, an update, the 80 MiB history loaded, held, trimmed, dropped, the
search cleared. Ten rounds, each one process per arm in the order M, M2, P:
main twice and this pull request's code with the harness, memory
only, 3,000 rows, transparent huge pages off for each process (set with
`prctl(PR_SET_THP_DISABLE)` and read back before the binary starts;
`scripts/thpoff607-v2.py`). The binaries were built once, by the commands
under Reproduce, and checked against their recorded sha256 before every
process. The production code P measured is this pull request's code at
commit ad4524b4, before the review fix that follows it (the trim's stamp
of held text, `text_kept.rs`; see the pull request for the review of
that change against these measurements). The harness commits on top of
it change the text cache's files only to compile
its test-only byte accessors into the build, to make one setter test-only,
and to add a module that reads the kept counts and unheld bytes
(`patches/head.patch`, files `text_cache.rs`, `text_cache_bytes.rs`,
`text_kept.rs`, `text_counts.rs` and the two `*_harness.rs`).

**Analysis.** `scripts/retention607-v2.py` was written, proved on planted
failures and on resamples of two earlier runs of the same binaries, reviewed
and frozen before this run; its verdict is `bytes-verdict.txt`. Its primary
reading is live bytes from the counting allocator, compared with main's
modal value over 20 processes, within 1 KiB: P's offset from main at every
clear, P's processes against each other, P's growth from the second clear
against main's, the teardown, and the text budget. Its secondary reading,
VmRSS, `[heap]` and peak, can only raise flags for investigation; its guard
`G` is the largest difference between any M and any M2 process in the run.
Earlier analyses of these binaries' runs were replaced before this run,
after one refused a run on page-refault steps and a later revision gave
exit 1 on resampled correct data. None of their results is used here.

**Result: exit 0, primary pass, no secondary flag**
(`job12-port/bytes-verdict.txt` line 22).

- **Live bytes.** P minus main's mode is 518,981 B at all 12 clears (lines
  2, 4), the value two earlier runs measured, which the analysis requires
  within 1 KiB. It is text P still holds after the clear: the first job 12
  run counted 6,392 layouts kept in P against main's 6,346, with the same
  12,736 shapings (its timing output, not in this folder). At the teardown
  P is +32 B (line 3). Every P process agrees with P's median within
  1 KiB (line 5).
- **Growth.** From the second clear to the twelfth every process of every
  arm grows by the same +1,060 B: +10 B a cycle, +330 B at cycle 4 and
  +650 B at cycle 8 (line 6). P's growth equals main's (line 7). It is the
  search field's undo history (`text_history.rs`), which is the same in
  this pull request and its base. Each cycle types "zqxjv" into the field
  and clears it; the typing joins the previous cycle's deletion step and
  the deletion opens a new one, so one step is added a cycle: the
  previous step's text after it becomes "zqxjv" (+5 B) and the new step's
  text before it is "zqxjv" (+5 B). A step is two `(String, Range<usize>)` snapshots,
  80 B, in a `Vec` whose capacity goes from 4 to 8 at the fifth step
  (cycle 4, +320 B) and to 16 at the ninth (cycle 8, +640 B). A model of
  these rules gives the measured growth at every clear to the byte; it was
  worked from the code, not confirmed by a run. The history keeps at most
  1,000 steps. The analysis fails main's own growth above 4 KiB.
- **Budget.** Unheld text is 45,830,624 B at every clear, at most
  16,775,275 B from the update that hides the rows to the next clear, never
  rising there, and never above 64 MiB (line 9; `bytes/P-*.txt`).
- **VmRSS and `[heap]`.** P minus main: −612 KiB VmRSS and −588 KiB `[heap]`
  at the last clear and at the teardown, −612 KiB peak (lines 11–19). This
  run's guard was wide, 11.8 MiB at the last clear and 56.9 MiB at the
  teardown (lines 11, 13), because three main processes differed from the rest: one
  made no heap step, one stepped only at cycle 12, and one's `[heap]` shrank
  by 54.6 MiB at the teardown as glibc trimmed its top. So this run would not
  have flagged a resident excess in P smaller than that. The earlier runs of
  the same binaries had guards of about 5 MiB.

**What live bytes do not count.** The counter is `stats_alloc`'s
instrumented system allocator as Rust's global allocator: it counts the size
requested through Rust's allocator, every thread. It does not count glibc's
chunk overhead and the free memory glibc keeps, file mappings (fontique maps
system font files), stacks, or C allocations: fontconfig and the libraries
it loads with dlopen (freetype, expat, libpng, zlib, brotli, bz2) allocate
about 170 KB through malloc outside the counter, measured with an
`LD_PRELOAD` shim, the same in P and main and constant from cycle 1 to the
teardown. The analysis's docstring says "the binary links only libc, libm
and libgcc_s and runs one thread (V2-DESIGN.md section 1)": it leaves out
these libraries, which are loaded at run time, and V2-DESIGN.md is a
working note that is not in this repository. The frozen file is kept as
it ran.

**What a pass does not show.** It shows the measured values stayed within
these bounds; it does not show that nothing leaks. These would pass:

- in live bytes, P-specific retention up to 1 KiB at the clears; shared
  retention made before the second clear, or up to about 3 KiB from there
  to the twelfth on top of the +1,060 B; memory held during a cycle and
  given back by its clear; a P leak matched by a majority of main's
  processes;
- in VmRSS and `[heap]`, retention up to `G` (about 4.7 MiB on data like
  the first earlier run, 6.7 MiB on the second, 11.8 MiB here); growth in
  steps of 2 MiB or more, or before the second clear; growth in 4 or fewer of P's 10 processes; creep
  under about 64 to 72 KiB over the run;
- anything outside the counter: C allocations, mappings, stacks.

The analysis gives exit 1 if a P process shows a transient live dip like
one main process did in an earlier run (−8,448 B at the first clear, gone by
the third); that did not happen here. A bulk file move on the machine
overlapped rounds 6 to 8; their readings are within the other rounds'
ranges except one M2 VmRSS 112 KiB above the other M2s (inside M's range)
and one P process with 16 steps whose faults exceed its VmRSS growth by
more than 8 KiB, against the other P processes' 12 to 15.

## Reproduce

Needs Linux with perf events (`kernel.perf_event_paranoid` 2 or lower),
`git`, `cargo` through rustup, `taskset` and `python3`.

Each job folder has `patches/head.patch`, the harness commit the job built,
against the public commit a2f04987 (job 12: against 37d4f617), and `patches/arm-<name>.patch` for
each arm that differs from that head. To build an arm:

```
git worktree add ../arm a2f04987
cd ../arm
git apply <job>/patches/head.patch
git apply <job>/patches/arm-<name>.patch   # not for the arm that is the head
cargo build --locked --profile judged -p vapors-perf --bin vapors-microbench
```

Job 12's memory binary, from its head patch and each arm:

```
cargo build --locked --release -p vapors-gui-bench-app \
  --features vapors-gui-bench-app/e562-bytes --example e605_bytes
E605_SEQ=competing-cycles E607_CYCLES=12 E562_ROWS=3000 \
  python3 job12-port/scripts/thpoff607-v2.py target/release/examples/e605_bytes
```

The head patches are measurement harnesses and were never merged: they add
the sequences, a counting allocator behind the `e562-bytes` feature, and
measurement accessors on `Document`. Each analysis takes the folder of a
job's outputs and prints its verdict. For example, from this folder:

```
python3 job12-port/scripts/retention607-v2.py job12-port/bytes
python3 job11-d/scripts/seqanalyse.py job11-d/timing
python3 job11-d/scripts/bytes605.py job11-d/bytes
python3 job1-c/scripts/job1-seqanalyse.py job1-c/timing job3-b64-b16/timing
```

`rounds.tsv` keeps each round's load averages. The processes that were busy
outside each job were cut from it, so the per-round lines of the
regenerated verdicts print those averages alone.

## Limits

- One machine, one page, glibc's allocator, transparent huge pages set to
  "always" (job 12: off for each measured process). The text estimate was fitted for one font, size and script.
- Instructions are not time. No latency was measured for this change.
- Memory is read at the end of each step, so a peak inside a step shows only
  in the process's VmHWM. A step that allocates and frees between two reads
  shows faults that never reach VmRSS.
- Jobs 9 and 10 measured memory on the libtest thread, in a glibc thread
  arena; jobs 11 and 12 on the main thread.
- One competing allocation size (80 MiB in pages of 256 orders) was
  measured.
- The harnesses are applied as patches, not built from this repository's
  history, and their bytes tests and example need the `e562-bytes` feature.

## How this was done

AI agents did the work: they proposed the revisions, wrote the harnesses,
ran the jobs, wrote the analyses and this study, and reviewed each other's
changes. A coordinating agent and the project lead decided what was tried,
which revision to port and what is claimed here. Independent agents checked
the job 9 and job 11 analyses on the saved raw files; that is a review, not
a replication. Nobody outside the project has repeated these results.
