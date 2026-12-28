# Microbench: the click-filter hot paths (entry 321, action 174)

Fast local measurements of the work behind the dashboard's click-filter
interaction and its layout reuse, so a change that makes those paths do more
work fails within minutes rather than in the next timed full-window round.
The round stays decisive for performance claims; this gives earlier,
cheaper signals.

There are two layers, kept apart:

1. **Work counters, which gate.** Unit-tier tests that run in `cargo xtask
   ci`, the gate and the pre-push hook, with no GPU and no PMU. The counts
   come from the dashboard's bundled DejaVu fonts (`fonts.rs`), with system
   fonts only as a fallback for missing glyphs; they were measured on one
   machine.
2. **Instruction counts and timings in a release build, on demand.**
   `cargo xtask microbench` compares the base revision with the tree and
   fails when a scenario's instructions rise past a limit set from their
   measured noise. Wall time is printed and never judged. No ci step runs
   it: GitHub's runners have no PMU.

## Summary (action 174, closed 2026-12-18)

Usage:

- `cargo nextest run -p vapors-gui-bench-app work`: layer 1, the exact work
  counts of a hide, a show, and layout with nothing changed, after one name
  changes and after the window narrows, at 80 and 160 orders. It runs in the
  unit tier, so in ci, the gate and the pre-push hook. Its 12 tests took
  1.05 s of wall time together on 2026-12-18 (0.01 to 1.05 s each).
- `cargo xtask microbench [--base <rev>]`: layer 2, on a clean tree. It
  compares instruction counts of the same five updates on 3000 orders, built
  judged, base against tree. It exits 1 when one rises more than 30 bp. It
  takes about 4.7 minutes with both builds up to date. It is not in ci.
- `cargo xtask microbench --timing`: the same, with each process pinned to a
  reserved core and advisory wall times. Only in a window the coordinator
  grants; on this machine its timing verdicts are normally withheld (below).

Evidence:

- Layer 1: the counts were the same in 20 runs of each family. A child edit
  refused, the layout cache bypassed, and isolation defeated each failed
  the tests that see them. Each boxes test failed against the wrong fresh
  layout, and the comparison failed on same-count boxes that differ.
- Layer 2: five A/A runs, three quiet and two under load, all passed. The
  largest tree-against-base difference was 13 bp, the largest spread 21 bp.
  The limits (30 bp rise, 50 bp spread) are about twice those. A loop of 2000
  `black_box` calls in `Lane::child_removed` leaves every work count
  unchanged, so layer 1 passes. Layer 2 failed it: hide +2.74%, exit 1.
  10,000 calls failed it at +14.4%, quiet and loaded.
- Timings: five runs in one window. Placement held for all 40 processes. Other
  work took 7 to 28% of the reserved core's sibling, mostly one Claude Code
  session that is not a managed worker and that the run may not touch. Wall
  time of A/A rounds spread 3 to 10%, and the 10,000-call regression moved
  hide's wall time by 4 to 6%, inside that noise. Every timing verdict was
  withheld, as the rules require.

Feasibility limits:

- The sibling of a reserved core cannot be kept free here without changing
  processes outside the managed workers, which is not allowed, so wall-time
  verdicts at a 2% effect are not reliable on this machine. Instructions are
  the gating signal; wall time is advisory.
- Layer 1's counts are from one machine and its fonts; a font change can move
  them, and the failure line says how to repin.
- Border work (G5) is GPU fragment work, which neither layer sees. It was
  parked (see the action's plan); `crates/renderer/src/border_strip_tests.rs`
  holds the band cut quad by quad.

## Layer 1: work counters

Run: `cargo nextest run -p vapors-gui-bench-app work` for every scenario,
or `filter_work` or `layout_work` for one family.

The tests mount the real dashboard headless, as gui-bench's `app` scenario
does, at 80 and 160 orders. The scenarios are in the library
(`crates/gui-bench-app/src/microbench.rs`, `Scenario`), so layer 2 runs the
same updates. There are two families:

- **Click filter** (`crates/gui-bench-app/src/tests/filter_work.rs`, pins in
  `filter_work_tests.rs`): the "Refunded" checkbox clicked as the
  benchmark's runner clicks it. Every fourth order from 1 is refunded, so a
  hide takes out a quarter of the order rows and a show puts them back.
  Hide and show are measured apart.
- **Layout reuse** (`layout_work.rs`, pins in `layout_work_tests.rs`): the
  dashboard laid out again with nothing changed; after the middle row's
  customer name is set (`Dom::set_text`) to one longer than any the
  dashboard generates; and after the window narrows from the spec's 1280 px
  to 1200 px.

Each scenario has two tests:

- **The counts of the update equal pinned values exactly**, at 80 and 160
  orders. Every count is exact, so a count that falls fails just as one that
  rises does. Pinning both sizes means a count that grows with the rows
  kept, rather than the rows changed, shows as a difference between the
  pins.
- **Every order row's border boxes equal those of a dashboard first laid out
  in the same state**, at 80 orders, for the `.order-row`, `.cell`,
  `.order-number`, `.order-avatar`, `.order-name`, `.pill`, `.track`,
  `.fill` and `.order-amount` boxes. This checks layout
  and placement only, not paint. For the click filter,
  `gpu_filter_band_pixels.rs` (gpu tier, at 120 orders) holds each hide and
  show frame to a full draw of the same state.

The counts are `microbench::Work` (`microbench_work.rs`); the failure lines
and the boxes comparison are in `tests/work_counts.rs`.

| count | what it is (`UpdateCounts`, `crates/elements/src/update_counts.rs`) |
|---|---|
| `rows_shown` | `.order-row` elements in the document after the update |
| `elements_restyled` | elements the style phase restyled |
| `boxes_built` | layout boxes built from the styled tree |
| `layout_calls` | times Taffy asked a box for its layout: cache hits, hidden layouts and reused baseline rows included |
| `boxes_laid_out` | times Taffy laid a box out instead of reading its cache |
| `children_edited` | elements whose box children an insert or remove edited in place |
| `children_edits_declined` | elements whose inserts and removes were built shallow instead, or built by an ancestor when they have no box |
| `order_splices` | paint order spliced for inserted and removed boxes (1 or 0) |
| `order_walks` | paint order walked over the whole tree (1 or 0) |
| `boxes_placed` | boxes whose rect layout worked out again |
| `boxes_painted` | boxes paint drew |
| `boxes_shifted` | boxes that moved or were cut by another clip whose kept paint was shifted instead of drawn |
| `scene_items_built` | scene items paint built |

A failure prints one line per count that differs: the scenario, the
metric, the pinned value, the value seen, whether it rose or fell, the fix
(the constants and file to repin) and the command to reproduce it. A count
can fall because a fast path was declined (`children_edited` 1 to 0), not
only because work was saved. Repin a fall only once the change is
understood and the boxes tests pass. A fall in a paint count
(`boxes_painted`, `boxes_shifted`, `scene_items_built`) also needs a pixel
check: for the click filter, `gpu_filter_band_pixels` passing; the
layout-reuse scenarios have no pixel test, so compare that update's pixels
with a full draw before repinning. Say in the commit which counts moved
and why.

### Pinned values, as first pinned

The current pins are the `HIDE`/`SHOW` and `UNCHANGED`/`RENAMED`/`NARROWED`
constants; this table is a snapshot from when each was first pinned (click
filter at af767492, layout reuse at 781b98c1, both 2026-12-18). Every pin
held unchanged on c938e511 (#750, absolute boxes placed directly).

| scenario | rows | restyled | built | layout calls | laid out | edited | declined | splices | walks | placed | painted | shifted | items |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| hide, 80 | 60 | 11 | 2 | 686 | 69 | 1 | 0 | 1 | 0 | 72 | 2 | 0 | 4 |
| hide, 160 | 120 | 11 | 2 | 1346 | 129 | 1 | 0 | 1 | 0 | 132 | 2 | 0 | 4 |
| show, 80 | 80 | 263 | 362 | 1019 | 567 | 1 | 0 | 1 | 0 | 371 | 92 | 0 | 55 |
| show, 160 | 160 | 523 | 722 | 1850 | 969 | 1 | 0 | 1 | 0 | 731 | 92 | 0 | 55 |
| unchanged, 80 | 80 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| unchanged, 160 | 160 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| renamed, 80 | 80 | 0 | 2 | 51 | 21 | 0 | 0 | 0 | 0 | 10 | 3 | 0 | 1 |
| renamed, 160 | 160 | 0 | 2 | 51 | 21 | 0 | 0 | 0 | 0 | 10 | 3 | 0 | 1 |
| narrowed, 80 | 80 | 0 | 0 | 3458 | 880 | 0 | 0 | 0 | 0 | 588 | 99 | 128 | 101 |
| narrowed, 160 | 160 | 0 | 0 | 6578 | 1680 | 0 | 0 | 0 | 0 | 1068 | 179 | 128 | 181 |

What the pins show on main today (measurements, not targets):

- A hide asks and places every kept row again: between 80 and 160 orders,
  `layout_calls` grows by 660 and `boxes_laid_out` and `boxes_placed` by 60,
  for 60 more rows kept.
- A show restyles and builds for the 20 more rows it puts in:
  `elements_restyled` grows by 260 (13 elements a row) and `boxes_built` by
  360. Its `layout_calls` grow by 831 and `boxes_laid_out` by 402, more
  than the boxes it builds; that extra layout is not explained yet.
- An update with nothing changed makes one layout call; every other pinned
  count is 0.
- A changed name does the same work at 80 and 160 orders: no other row is
  laid out again.
- Narrowing the window lays every row out again, so its work grows with the
  rows: `boxes_laid_out` grows by 800 and `layout_calls` by 3120 for 80 more
  orders.

The sizes (`FEW` and `MANY` in `work_counts.rs`) are 80 and 160 because both
put the orders list in lane frames, as the benchmark's 3000 orders do. At 40
orders a hide leaves 30 rows and the lane is not framed (`lanes_framed` 0,
damage declined `FramesMoved`), so every moved box is painted again (553
boxes); at 44 orders and above the lane is framed and a hide paints 2 boxes.
The benchmark never meets that 40-order case, so it is not pinned.

### Noise

The counts are deterministic. For each family, 20 separate runs of one
build (20 processes, so 20 hash seeds) all passed the exact pins: a spread
of 0.

### Cost to the test flow

Test profile (`opt-level = 1`, `Cargo.toml` `[profile.test]`), 12 logical
CPUs. The 12 tests matching `work` take 0.004 s to 1.4 s each. Run in
parallel on their own, they finished in 0.74 s to 1.71 s wall time over 20
runs. In S1 (on af767492) the click filter's 5 tests at the time (the
failure-line test has since moved to `work_counts_tests.rs`) took 0.60 s
to 0.99 s.

### Deliberate regressions

Each was applied in the file named, run, and reverted; after each, all the
tests pass again.

- **Show rebuilds every row** (`crates/elements/src/layout/child_edits.rs`,
  `note_inserted` refuses the child edit, so a show builds the list
  shallow): `a_show_does_its_pinned_work_at_each_size` failed, naming
  `children_edited` 1 to 0, `children_edits_declined` 0 to 1,
  `layout_calls` 1019 to 1072 and `boxes_placed` 371 to 431 at 80 orders
  (1850 to 1971 and 731 to 851 at 160). The hide test passed.
- **Hide rebuilds every row** (`child_edits.rs`, `note_removed` refuses the
  child edit): `a_hide_does_its_pinned_work_at_each_size` failed, naming
  `children_edited`, `children_edits_declined` and `layout_calls` 686 to
  625 at 80 orders.
- **Layout cache never read** (`crates/elements/src/layout/tree.rs`,
  `lay_out` calls its layout closure directly instead of through
  `compute_cached_layout`): every count test failed. For example
  `renamed, 80 orders: boxes_laid_out pinned 21, seen 434`, `unchanged,
  160 orders: boxes_laid_out pinned 0, seen 2`, `hide, 80 orders:
  layout_calls pinned 686, seen 9643`. The unchanged boxes test also
  failed, on a debug check in `frames_lane_meeting.rs:118`.
- **Isolation check defeated** (`crates/elements/src/layout/isolated.rs`,
  `isolate` reports every compared box as `Differs`): the renamed, hide
  and show count tests failed, each on `layout_calls` alone, which fell:
  51 to 50 renamed, 686 to 624 for a hide at 80 orders, 1019 to 1018 for a
  show. No other count moved. On this page the check costs layout calls
  (62 in a hide at 80 orders) and saves nothing these counts see. A
  ceiling would not catch its removal; the exact pin does.
- **Boxes check on same-count boxes** (`filter_work_tests.rs`, the fresh
  layout laid out again at 1200 px): the hide boxes test failed on
  `.order-row`, rows 992 px wide after the click and 912 px in the fresh
  layout. Comparing a hide with a fresh layout that has the refunded orders
  shown also failed on `.order-row`, though that one also differs in row
  count. Three breaks meant to leave kept rows at stale positions after a
  hide did not reach the boxes test:
  - placing only the first child in `LaneView::each_offset_from`
    (`layout/lane_view.rs`) passed with unchanged counts: that code is not
    on this path;
  - keeping the old rect of a kept framed box in `placement_walk.rs` `put`
    also passed with unchanged counts;
  - leaving a removed row in the lane tree in `Lane::child_removed`
    (`layout/lane.rs`) was caught first by the elements crate's own debug
    check (`layout/layout_check.rs:141`), which panicked in all four
    click-filter scenario tests.

  So a stale-position break in vapors has not yet been shown failing the
  boxes test itself; the comparison has been shown to fail on same-count
  boxes that differ.
- **A count missing from the failure lines** (`filter_work.rs`, before it
  moved to `work_counts.rs`): `assert_pinned` also checks that `Work`'s own
  equality agrees with the per-count lines. So a field added to `Work` but
  not to `Work::named` fails when it differs from its pin. Observed:
  `named` reading `scene_items_built` as 0, with that pin off by one, failed
  "Work::named leaves out a field of Work that differs".

## Layer 2: `cargo xtask microbench`

Run, on a branch with its changes committed: `cargo xtask microbench`, or
`cargo xtask microbench --base <rev>` to compare with another revision than
the merge-base with origin/main.

The command:

1. Refuses a tree with changes, as `cargo xtask scaling` does.
2. Checks the base out in its own worktree, `~/.cache/xtask-microbench-base`
   (made on first use, reused after, refused if it has changes), with its
   own target directory there.
3. Builds `vapors-microbench` (`crates/perf/src/microbench_main.rs`) with the
   judged profile (release, one codegen unit) in the tree and at the base.
4. Runs the two in alternating rounds, swapping which runs first each round,
   each process as an xtask step under nice 10 (which can move wall time, not
   instructions).
   Each process runs every scenario of layer 1 on 3000 orders, the
   benchmark's page: 2 warmup runs, then 15 kept. Each run prepares a fresh
   dashboard and then counts the instructions (this thread, user space,
   Linux perf events) and the wall time around the scenario's update alone
   (`Prepared::act`). A run whose work counts differ from the first run's is
   refused.
   The renamed scenario finds the row it renames while it prepares, so its
   update is the write of the name and the layout after it. The search
   reads every element's class, and its instructions are counted apart on a
   last line, `microbench-diagnostic name=renamed_search`, which the judge
   prints for each process and judges nothing by. A tree process that
   does not print it exactly once is refused (the base may predate it). A
   line beginning
   `microbench` that is neither a scenario's nor a diagnostic's, or a
   diagnostic line of another shape, is refused.
5. Prints a row per scenario: the median over rounds of each round's
   instruction median for base and tree (nearest rank, so of 4 rounds the
   lower middle one), the change, each side's spread
   (the round medians' range over their median), the wall medians, the
   verdict and the work counts that moved.
6. Ends `microbench: pass|fail|withheld <base>..<tree>`. It exits 1 unless it
   passed.

A scenario **fails** when the tree's instructions are more than `MAX_RISE_BP`
hundredths of a percent above the base's (`xtask/src/microbench_verdict.rs`).
Its line names the scenario, both counts, the limit and the command to
reproduce it. The verdict is **withheld** when either side's spread is over
`MAX_SPREAD_BP`; that check comes first, so a regression measured on a noisy
machine reads `withheld`, which also exits 1. The rise is rounded down to
whole hundredths of a percent before the comparison. Wall time never decides
anything.

The command refuses rounds whose scenarios differ between base and tree, lines
that ran other orders or runs than it asked for, and a round that counted 0
instructions. Two runs at once would share the base worktree, and the second
would check out its own base under the first; nothing stops that yet, so run
one at a time.

### Layer 2 noise

Measured on 2026-12-18 at 0bfb2ae1, with `cargo xtask microbench --base HEAD`
(the same commit as base and tree, each built in its own target). There were
five A/A runs: three on a quiet machine (no other cargo or rustc, xtask's
quiet held) and two under six busy loops, one per physical core. One
Claude process, pid 1170, ran throughout (logs in the action's local
folder, `s3-aa/`).

| | largest difference, tree against base | largest spread of one side's round medians |
|---|---|---|
| quiet (3 runs) | 10 bp (hide, +0.10%) | 21 bp (hide) |
| loaded (2 runs) | 13 bp (hide, −0.13%) | 14 bp (hide) |

Show, renamed and narrowed stayed within 1 bp. Unchanged (about 21,000
instructions) moved by at most 7 instructions (3 bp). Every run passed, and
each scenario's work counts were the same in every round.

`MAX_RISE_BP` is 30, about twice the largest difference. `MAX_SPREAD_BP` is 50,
about twice the largest spread (24 bp, on the regressed side of the A/B
below). Wall time moved more: in one loaded run narrowed's wall median was
62.7 ms on the base and 46.5 ms on the tree, the same commit. It is not
judged.

A deliberate regression, a loop of 2000 `black_box` calls in
`Lane::child_removed` (`crates/elements/src/layout/lane.rs`), on the hide's
path, leaves every work count unchanged. Layer 1
passes on it. `cargo xtask microbench --base 0bfb2ae1` failed:

```
hide         207518690    213218177    +2.74%       9/24           46559/47496              ROSE       -
microbench: hide instructions rose 2.74% (base 207518690, tree 213218177), over the 100 bp allowed; fix: find what the change makes this update do (its work counts above, cargo nextest run -p vapors-gui-bench-app work); reproduce: cargo xtask microbench --base 0bfb2ae1
microbench: fail 0bfb2ae1..860f992b
```

That run's limit was the placeholder of 100 bp, which the A/A runs then
replaced with 30. The other four scenarios held.

### Layer 2 cost

A run takes about 4.7 minutes on a quiet machine with both builds up to date
(283 s and 282 s). Each of its 8 processes takes 35 to 36 s (the slowest of
48 took 40.8 s, under load). It takes 5.7 minutes under the load above. The
first run on a machine also builds the base into its own target: 211 s,
508 s in all. After a change to vapors-elements, the tree's rebuild took 94 s.
None of this is in ci or the gate.

## Timings on a reserved core: `cargo xtask microbench --timing`

Run only in a window the coordinator grants, never during a P2 round:
`cargo xtask microbench --timing [--base <rev>]`. It does everything the
plain command does, judges instructions the same way and exits the same
way. It also pins each process to one CPU and prints wall times per
scenario. Those are advisory and never change the exit code.

Steps added by `--timing` (`xtask/src/microbench_timed.rs`,
`microbench_cpu.rs`, `microbench_watch.rs`):

1. Take xtask's quiet lock for the run (25 minutes at most, every process at
   its deadline; ended when the command ends), so our own ci, test and gate runs wait. Other workers'
   builds are held by the coordinator, not by this command.
2. Read the physical cores from `/sys/devices/system/cpu/cpu*/topology/
   core_cpus_list` and each CPU's busy time from `/proc/stat` over 5 s.
   Choose the least busy core that does not hold CPU 0 and whose CPUs are all
   in this process's `Cpus_allowed_list`. One of its logical
   CPUs is reserved for the measured process. The quiet lock keeps our ci,
   test and gate runs from starting, but nothing keeps other work off the
   other logical CPU, its sibling, xtask's own sampling included: what runs
   there is measured as interference (step 4).
3. Start each process as `taskset -c <cpu> vapors-microbench 3000 15`, at the
   default priority rather than xtask's nice 10. Every 50 ms, read the CPU
   each of its threads last ran on (`/proc/<pid>/task/*/stat`, field 39), its
   own CPU time (fields 14 and 15 of `/proc/<pid>/stat`) and the reserved
   CPU's `scaling_cur_freq`. Before and after it, read the busy time of the
   reserved CPU and its sibling from `/proc/stat`, and the highest thermal
   zone.
4. Print a line per process: the CPUs it was seen on, its own time against
   its wall time, the share of the reserved CPU and of the sibling that other
   work took, the clock range and median, and the temperature before and
   after.
5. Print a row per scenario: the median over rounds of each round's wall
   median, each side's spread, and `slower`, `faster`, `same` or `withheld`.

Affinity keeps our process on the reserved CPU but does not keep anything
else off it or its sibling. The command changes nothing outside its own
processes: no other process is moved, reniced, stopped or put in a cgroup. The
interference in step 4 is how much exclusivity a run had, measured. Other
work's share of the reserved CPU is that CPU's busy time less the process's
own. Its own time is read at the last sample, up to 50 ms before it exits,
and `/proc/stat` is read just before it starts and just after it ends, so
the share is overstated slightly: by up to 5 ticks, plus those few
milliseconds.

Every timing verdict of a run is withheld when any process was seen on
another CPU, when other work took more than `MAX_INTERFERENCE_BP` of the
reserved CPU or of its sibling, when a process's clock was not read, or when
the processes' median clocks range more than `MAX_CLOCK_DRIFT_BP`
(`xtask/src/microbench_timing.rs`). A scenario's verdict is also withheld
when either side's spread is half of `MIN_EFFECT_BP` or more. Otherwise a
change of more than `MIN_EFFECT_BP` is slower or faster, and less is the same.
The three limits are 200, 500 and 200 bp. They are kept strict (coordinator,
2026-12-18): a verdict that cannot be relied on is withheld, not reported.

### What the first timing runs showed

Five runs on 2026-12-18 in a granted window: two quiet A/A, one A/A with six
busy loops of ours on cores 1 to 3, and a quiet and a loaded A/B against
10,000 `black_box` calls in `Lane::child_removed` (logs in the action's local
folder, `s4-timing/`).

- Placement held. Every thread of all 40 processes was seen only on its
  reserved CPU, and the chosen core was never CPU 0's.
- On the reserved CPU, other work took 0.1 to 0.6% of a process's run when the
  machine was quiet (16% in one process) and 1 to 3% under our load.
- On the sibling, other work took 7 to 28% of every process's run, quiet or
  loaded. In the run that sampled running threads each second, 27 of the 30
  threads seen on the sibling belonged to one long-running Claude Code
  session that is not one of the managed workers. The run may not move,
  renice or stop it, so the sibling cannot be kept free on this machine as it
  is used now. Two of the 30 were managed workers and one was the sampler.
- The reserved CPU's median clock ranged 3500 to 3693 MHz between processes
  when quiet, and 3581 to 3592 MHz under load.
- Wall time of A/A rounds spread 3 to 10% for most scenarios, and base and
  tree differed by up to 4%.
- Instructions caught the A/B both times (hide +14.4%, exit 1). Hide's wall
  time rose 6.0% quiet and 4.2% loaded, inside the A/A noise.

Every timing verdict of the five runs was withheld, for the sibling's
interference (and in one run also clock drift). On this machine the wall
times are therefore advisory and normally withheld; instruction counts are
what the command judges.

## Compact regions (E559, 2026-12-25)

With compact regions each order row's number and amount cells are row
regions: their span and text (4 members a row) are held in the regions'
records and are not main-tree boxes. The layer 1 pins of the show, of
narrowing and of `search_vacate` moved with that; each pin's comment
says which count moved, why, and which test in vapors-elements holds the
member side (`layout/region_bench_show_tests.rs` on the order row's
template, `layout/region_member_asks_tests.rs`). Those pins read only
the main tree's counts and cannot fail on member work on the bench page
itself.

Instructions of the five updates, `vapors-microbench <orders> 15` built
with `cargo build --profile judged -p vapors-perf --bin vapors-microbench`
at main bf39075b (base) and at d317de36 (tree), 4 alternating rounds,
least of the rounds' medians. Spread across rounds was at most 0.17%.

| orders | update | base | tree | difference |
|---|---|---|---|---|
| 80 | hide | 9,650,778 | 9,457,861 | -2.00% |
| 80 | show | 13,664,270 | 13,384,467 | -2.05% |
| 80 | unchanged | 19,792 | 20,628 | +4.22% (+836) |
| 80 | renamed | 836,407 | 838,686 | +0.27% |
| 80 | narrowed | 6,792,788 | 6,379,562 | -6.08% |
| 160 | hide | 14,601,809 | 14,200,194 | -2.75% |
| 160 | show | 20,979,210 | 20,612,879 | -1.75% |
| 160 | unchanged | 20,916 | 21,762 | +4.04% (+846) |
| 160 | renamed | 1,198,301 | 1,200,377 | +0.17% |
| 160 | narrowed | 12,334,100 | 11,494,972 | -6.80% |
| 3000 | hide | 211,295,623 | 201,328,919 | -4.72% |
| 3000 | show | 268,301,668 | 265,467,927 | -1.06% |
| 3000 | unchanged | 20,949 | 21,802 | +4.07% (+853) |
| 3000 | renamed | 14,115,178 | 14,118,150 | +0.02% |
| 3000 | narrowed | 216,462,128 | 200,776,649 | -7.25% |

Two differences are costs:

- **An update with nothing changed does about 850 more instructions**
  while a region stands: its layout makes the region evaluator and
  takes and returns the kept shapes. This is over layer 2's 30 bp limit
  for `unchanged`. A page on which no region stands makes no evaluator
  (`layout/region_evaluator_skip_tests.rs`).
- **A show lays out more boxes than main** (`boxes_laid_out` 969 -> 1031
  at 160 orders, 2,828 -> 5,164 at 3,000), though it does fewer
  instructions. Main answers a number or amount cell by copying an
  earlier row's cell whose text measures the same; a region root is
  copied only when its strings are equal. Follow-up, not done: reuse a
  root's layout answer across rows whose items measure the same, each
  row keeping its own text runs (a run is never copied by its
  dimensions; `region_transfer_tests.rs`
  `rows_whose_numbers_measure_the_same_each_paint_their_own_string`
  holds that each row paints its own string).

## Off-screen rows deferred (E709, 2026-12-27)

A row of a long list that shows no part is built as its own box alone
(`crates/elements/src/layout/row_defer.rs`); 4 order rows meet the
spec's window. The layer 1 pins of the hide, the show, the changed name,
narrowing, `search_vacate` and `resize_counts` moved with that; each
pin's comment says which count moved and why. The statements under
"Pinned values, as first pinned" describe main before this. A hide's
pinned work is now the same at 80 and 160 orders (its `layout_calls`
grew by 660 for 60 more rows kept); a narrowing's `layout_calls` grow by
1 a row where they grew by 23; and the changed name is now in a row off
screen.

Which lists defer rows. The container is `display: block` with 16 or
more element children; x is clipped at or above it before anything
scrolls x and before any out-of-flow box that does not clip x; and at
least one box clips its y: the container itself or a
box above it, as far as the first out-of-flow box, the root and the
body not counted. The container's own clip counts only when its height
is set by something other than its rows (a height, a greatest height, a
flex or grid container, or a top and a bottom inset). A row is in flow
with margins in pixels of 0 or more and no inset, every child box of it
is absolutely positioned, and the row's size does not depend on what is
in it; `layout/row_bound_form.rs` holds the rest of what a row must be.
These lists build every row, as main does:

- a list with no such y clip, for example one that only the viewport
  bounds;
- a list where an in-flow child of the container (a row or a box beside
  the rows), or a box under such a child through blocks that clip
  nothing, has a block margin that is negative, a percentage or a
  `calc()`;
- a list inside a box that could itself be a row, and the lists inside a
  deferred row;
- every list while an accessibility consumer is attached.

Rows are sought, each update that changes something, inside the hull of the viewport and the
intersection of the list's y clips, so a hit at any point inside those
clips answers what a full build answers.

`cargo xtask microbench`, judged build, 3 alternating rounds, base main
d184f5ab (template instances merged) and this work merged with it as
the tree (a tree that differs from this section's commit in comments
and this file only); it ends `microbench: pass`:

| scenario | base | tree | change | verdict |
|---|---:|---:|---:|---|
| hide | 201,182,379 | 70,180,577 | -65.11% | held |
| show | 273,892,281 | 175,467,967 | -35.93% | held |
| unchanged | 14,967 | 13,440 | -10.20% | held |
| renamed | 18,444,188 | 18,176,923 | -1.44% | held |
| narrowed | 201,459,836 | 62,091,883 | -69.17% | held |

The unchanged update (E721). Before its last change this work cost the
unchanged update more than main: under Callgrind, 6 processes a side,
14,483 to 14,497 instructions against main's 14,420 to 14,429, over the
judge's 30 bp, and the judge withheld or failed that row in four runs
of five at an earlier head of this work. 12,248 of each side's
instructions are the shared-style sweep. The rise had three parts: the
update's entry has two callers of its one pass, so the compiler made
calls of what main has inline; the paint grew by a pointer, and the
quiet update moved the paint out of the document and back, which is 4
of its 9 calls of a libc copy routine and 1,532 of its instructions on
main; and the checks this work adds, about 15. The quiet update now
changes the paint where the document holds it and moves it nowhere. The two
callers, the pointer and the added checks remain. In a second measurement, from one
run directory after the merge with template instances, 2 processes
each: main 14,444 to 14,446, this work before 14,555 to 14,569, now
12,931, with the copy routine at 200 where
main's is 1,730 to 1,732.

The dashboard at 3,000 orders, step by step: instructions of each update
under Callgrind, the update's time in a native run (the median of 5),
and live heap after it; judged build, main 2c7a742e and this change.
Measured with a test harness that is not in the repository. After every
step both builds answered the same border box, padding origin and
visibility for every node under every order row and the same hits on a
16 px grid, and drew the same frame.

| step | orders shown | main | this change | main ms | this change ms | live heap, main | this change |
|---|---:|---:|---:|---:|---:|---:|---:|
| first update | 3,000 | 1,337.5M | 490.2M | 362.9 | 92.9 | 196.7 MB | 79.7 MB |
| search typed, no match | 0 | 169.0M | 23.1M | 58.4 | 5.1 | 117.8 MB | 43.2 MB |
| search cleared | 3,000 | 954.0M | 420.9M | 218.2 | 76.7 | 163.4 MB | 60.6 MB |
| search typed, 1,310 match | 1,310 | 185.3M | 37.7M | 60.7 | 6.7 | 132.6 MB | 51.0 MB |
| search cleared | 3,000 | 596.2M | 248.3M | 149.1 | 43.5 | 156.0 MB | 60.2 MB |
| scroll by 600 px | 3,000 | 0.71M | 7.83M | 0.23 | 1.80 | 155.2 MB | 60.7 MB |
| name changed on screen | 3,000 | 0.51M | 0.19M | 0.29 | 0.13 | 155.3 MB | 60.7 MB |
| name changed off screen | 3,000 | 0.35M | 0.15M | 0.20 | 0.10 | 155.3 MB | 60.7 MB |
| scroll to the end | 3,000 | 2.86M | 22.03M | 0.79 | 4.52 | 155.7 MB | 60.9 MB |
| scroll to the top | 3,000 | 0.11M | 14.46M | 0.07 | 3.12 | 155.7 MB | 60.8 MB |

A second trace mixes the same kinds of step with a search for "al" (231
orders); its ratios are the same kind (a search step 0.15 to 0.44 of
main's instructions, a scroll 3.6 to 4.7 times main's). The 20 updates
of both traces sum to 5,493M on main and 2,180M with this change.

Scrolling in small steps, 164 updates: one jump of 600 px, 40 steps of
16 px in the middle of the list, a jump to near the end, 60 steps of
16 px into the end and 60 back out. On main every one of them is 0.09M
instructions and about 0.04 ms. With this change:

| part | updates | instructions, median | largest | ms, median | largest median | boxes built |
|---|---:|---:|---:|---:|---:|---:|
| jump of 600 px | 1 | 8.10M | 8.10M | 1.66 | 1.66 | 169 |
| 16 px steps, middle | 40 | 0.51M | 1.06M | 0.17 | 0.39 | 180 |
| jump to near the end | 1 | 13.19M | 13.19M | 2.70 | 2.70 | 254 |
| 16 px steps into the end | 60 | 0.56M | 17.86M | 0.19 | 9.00 | 257 |
| 16 px steps out of the end | 60 | 0.57M | 17.90M | 0.19 | 3.76 | 283 |

Of the 16 px steps in the middle, the 24 that bring a row on screen are
0.76M at the median and the 16 that bring none are 0.11M. One update in
each direction at the end is 17.9M: the order splice declines
(`LayerUnanchored` going in, `FreedBeforeThumb` coming out) and the
paint order is walked afresh. Going in, that update took 8.9 to 9.3 ms
in 4 of 5 runs and 21.0 ms in one; it is the only update of the 164
over 8.3 ms in any run. Coming out it took 3.6 to 6.2 ms.

Costs:

- **A scroll builds the rows that come on screen.** 600 px builds 169
  boxes (an order row has 14): 7.83M instructions, 1.8 ms, against
  main's 0.71M.
- **First mount with node-free rows (feature `e712-node-free`, off by
  default) costs 0.32% more than main.** No node-free row is deferred,
  and the list's head row, a row of nodes, is: it is built alone in
  the first pass and in full in a second. Under Callgrind, the
  dashboard's first update at 3,000 orders in a judged build, 2
  processes each: main 1,372.0M and 1,372.2M, this work 1,376.4M
  twice; with the head row built at once (not made: 4 row tests
  failed, one of them a comparison with the full build) 1,373.8M and 1,374.1M, so the
  second pass is about 2.5M. The default build's first mount is 510.8M
  against main's 1,365.1M.
- **A fast jump drops more frames than main at 144 Hz, and this work
  does not fix that.** Each update of a jump builds the rows it shows
  for the first time: a 40,000 px jump at 3,000 orders is 12.88M
  instructions against main's 3.63M, about the same paint (3.87M against
  3.60M) and 8.36M of building and laying out rows, 2.30M of it shaping
  49 texts. It is one pass and lays no row out twice. In a compositor
  at 144 Hz (1280x800, 20 iterations a side, on a host that was not
  quiet) a 400,000 px/s fling dropped 19.0 frames a second against
  main's 9.2, with 5.5 ms of app CPU a frame against 4.4; at 60 Hz
  neither drops a frame. Glides and 8,000 px/s flings showed no
  difference outside the spread between sessions. The native frame loop
  makes more frames than the display shows (1.4 to 2.6 commits a
  refresh on both builds), so some of the rows a jump builds are for
  frames the compositor discards; the document cannot tell which. The
  figures are of this work before its merge with template instances.
- **A scroll to the end or to the top also walks the paint order**
  once, as above: 22.0M and 14.5M, 4.5 ms and 3.1 ms.
- **A read of a node under a deferred row lays that row out by itself**
  the first time at a row size and scale (`row_record.rs`): after the
  search was cleared, reading every node under all 3,000 rows took
  476 ms where main took 67 ms, and left 4.9 MB more live where main's
  read left 0.5 MB. A reader of one node pays for one row.
- **An update that brings rows into the window where none was expected
  takes two passes**: each row alone, then the rows in the window in
  full. A scroll whose rows are expected from the last paint, as in the
  traces here, is one pass. The hover under a resting pointer moves
  once, after the last pass. An update that has not settled after three
  passes (the row proof excludes it; debug and test builds stop on it)
  reports an error through `tracing`, builds every row in one more pass
  and defers no row of that document again. `UpdateCounts` sums the
  passes' work counts (a count of what is live or framed is the last
  pass's), so a count documented as 1 or 0 can read up to 4 after such
  an update, each reason field is the first pass's that gave one, and
  `damage_since` answers `None` for the revision drawn before it (the
  first pass's paint was not drawn), so the frame is drawn in full.
- **A list whose own box grows with its rows, with no other y clip, and
  whose height the rule above takes to be set by something else** (a
  flex item that does not shrink, a height of 100% of an auto-height
  box) has every row in its window: each row is built alone and then in
  full, which is more work than main does.

Every search step and every scroll of these traces is drawn whole, on
main and with this change alike (`damage_decline` `FramesMoved`, or
`OrderWalked` at the list's ends); the name changes are not. The trace
of which updates were drawn whole is the same on both.

## The renamed scenario's update without its search (2026-12-28)

Until this change the renamed scenario searched for its row inside the
counted update: `by_class` reads every element's class, which at 3000
orders was about 19.4M of the act's 19.9M instructions under Callgrind.
A change that left the update alone moved the judged number by 3.11%
through that search. Both binaries made the same 4,160,172 compares from
`Attributes::get`, with the same lengths (98% of them 5 bytes), results
and contents, at different addresses. glibc's AVX2 `memcmp` takes a longer
path for lengths 2 to 31 when the two operands' page offsets or-ed
together are over 0xfe0, and that held for 48,057 of the calls in one
binary and 2,323,437 in the other.

The scenario now finds its row while it prepares (layer 2, step 4). On
3000 orders, judged build, medians over 4 rounds:

| renamed | instructions |
|---|---:|
| before: search, write and layout | 19,030,566 |
| after: write and layout | 443,399 |
| the search, on the diagnostic line | 18,587,321 |

The first judge run of the change compares the two shapes by name, so it
reports the scenario 97.67% lower; from the next base on both sides hold
the same shape. The other scenarios moved by at most 0.08%, and the work
pins did not change.

With a 5,000-turn loop added to the write, the judge reported renamed
443,405 to 463,361 (+4.50%, ROSE) and failed. The same 19,956
instructions are 0.10% of the old whole act, under the 0.30% limit.
