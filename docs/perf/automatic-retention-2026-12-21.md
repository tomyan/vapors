# Automatic retention of keyed rows: what removing and restoring them costs (2026-12-21)

A `.wisp` author writes a keyed `{for}` and the framework keeps every row
between updates: its nodes, signals, layout boxes and paint. This study
measures what that costs when a search removes all the rows of a long
list and puts them back, compares it with egui, which keeps no rows, and
records what was tried to make it cheaper, including what did not help.

It is for people working on Vapors, and for anyone weighing a retained
design against an immediate-mode one. Earlier performance work is listed in
[retrospective-2026-12-21.md](retrospective-2026-12-21.md).

## Findings

- **Removing rows is dearer in Vapors, by a wide margin.** On public
  commits, hiding all of 3,000 rows takes 278.8 M instructions on main and
  225.2 M with pull request 756 (reproducible). egui's pass for the same key
  takes 6.0 M (exploratory).
- **Putting them back costs Vapors five to seven times as much as
  removing them:** 1,535 M instructions (reproducible).
- **No single structure holds the cost of removal.** Skipping any one
  removal pass takes off 9% to 15% of the instructions; skipping paint,
  document and owner teardown together leaves 71% (reproducible).
- **On screen, a local build answered `z` in 62 ms and egui in 4.7 ms** at
  3,000 rows, in one sitting on one machine. Putting the rows back took 238
  and 84 ms (archived).
- **A stack of local changes shortened removal.** Typing `z` fell from 106
  to 49 ms against main in a second sitting (archived). Part of that stack
  is pull request 756. The sessions cannot say how much each change gave.
- **The largest cut came from not visiting the removed boxes at all.** A
  prototype that builds the remaining boxes afresh took 55% off the
  instructions of typing `z`, and the update fell from 34.4 to 15.3 ms at
  3,000 orders, in a run with no window or GPU work. It applies only when nearly every row goes, moves work to
  after the present and uses more memory when the rows come back before that
  work is done (exploratory).
- **Not solved.** No change measured here brings removal near egui's cost.

## Which results you can check

| label | meaning |
|---|---|
| **reproducible** | counted by the kit below on public commits; the raw output is in `automatic-retention-2026-12-21/` |
| **archived** | timed in a window before this study; the samples and the script that makes the table are here, but the sessions are not reproducible from public sources: a Vapors build in each set and the changes to the timing runner are not public |
| **exploratory** | from a local revision or a tool that is not public, or quoted from a pull request and not repeated here; no raw data here. Read as a lead to follow |

A figure marked *inferred* was calculated from another, not measured.
Times from different sittings are never compared with each other here.

## The update measured

The page is the dashboard of [gui-bench](https://github.com/zortax/gui-bench)
at 1,280 x 800, which Vapors builds in `crates/gui-bench-app`. Its orders
list has 1,000, 3,000 or 10,000 orders and is not virtualized. Four edits
of its search field are measured:

| edit | rows before | rows after |
|---|---|---|
| type `z` | all | none: no customer's name holds a z |
| clear `z` | none | all |
| type `n` | all | those with an n: 1,310 of 3,000 |
| clear `n` | 1,310 of 3,000 | all |

The five gui-bench apps compared here filter with the same function (`visible`
in `apps/shared/dashboard.rs`), and Vapors' own memo applies the same rule:
lowercase both strings, then `contains`.

On `z`, Vapors takes each row out of four retained structures. A row is 13
elements, 5 text nodes and a marker node in the document, 18 layout boxes
(pinned by `search_work.rs` in pull request 756), its signals and effects,
and the painted parts of its boxes.

egui is an immediate-mode library: its
[README](https://github.com/emilk/egui) says an immediate mode GUI "does a
full layout each frame". In gui-bench's egui app each pass builds a row for
each order the filter accepts. When it accepts none, there is no row to
build and none to remove. egui does keep each text's layout between passes.
`Fonts::begin_pass` calls `flush_cache`, which drops the layouts the
previous pass did not use (`text/fonts.rs` and `text/galley_cache.rs` in
epaint 0.37.0), so the removed rows' text is freed in the pass after the
key.

## Counts (reproducible)

`main` is bef198ec with the search scenarios added. `pr756` is d39142ce,
the head of [pull request 756](https://github.com/tomyan/vapors/pull/756),
open when this was written: bef198ec plus a change that vacates freed
layout boxes in place. A third build, `controls`, is used only for the
skipped passes below. Counts are of user-space instructions on the
updating thread: the edit, style, layout and paint recording. Event
delivery, GPU encoding, the GPU and the present are left out. Medians of 5
runs.

Instructions of one update by orders shown before (typing) or after (clearing):

| tree | update | 1,000 | 3,000 | 10,000 | an order |
|---|---|---|---|---|---|
| main | type z | 95.33 M | 278.79 M | 952.03 M | 95.2 k |
| pr756 | type z | 76.04 M | 225.23 M | 760.15 M | 76.0 k |
| main | clear z | 541.60 M | 1535.59 M | 5013.16 M | 496.8 k |
| pr756 | clear z | 541.69 M | 1535.52 M | 5013.19 M | 496.8 k |
| pr756 | drain after typing z | 11.03 M | 33.09 M | 110.29 M | 11.0 k |

Key n, 3,000 orders:

| tree | type n | clear n |
|---|---|---|
| main | 274.78 M | 656.72 M |
| pr756 | 239.89 M | 657.08 M |

- Each of the four updates grows in line with the rows. On `pr756` a row
  costs about 76,000 instructions to remove and 497,000 to put back.
- Vacating boxes in place takes 19.2% off typing `z` at 3,000 orders and
  20.2% at the other two sizes. It leaves both clears within 0.1%.
- Typing `n` removes 1,690 rows and keeps 1,310, and costs about as much as
  removing all 3,000. The per-row cost of `z` does not carry over to an edit
  that keeps some rows.

### The same edits in egui (exploratory)

gui-bench's egui app at f0644e8, driven without a window by an unpublished
harness; means of 25 passes. A pass is the whole UI plus tessellation, so
it covers more of the frame than the Vapors counts do.

| pass | 1,000 | 3,000 | 10,000 |
|---|---|---|---|
| type `z` | 3.45 M | 6.00 M | 14.94 M |
| the next pass, which frees the rows' text | 7.60 M | 17.19 M | 50.73 M |

From 3,000 to 10,000 orders the typing pass grows by 1,280 instructions an
order, for the filter. A pass that shows all 3,000 rows costs 276.6 M
instructions, and egui pays that each time it repaints with them shown.
Vapors does not run an update when nothing has changed.

### Work left until after the frame

Vapors drops the removed nodes after the present. That "drain" is 33.1 M
instructions at 3,000 orders, about 11,000 a row, in addition to the 225.2 M
of the update. The app does it in portions,
starting after the present, and input never does it. A key that arrives during a portion
waits for that portion to end, which was measured at about 1 ms on an
earlier click that hides rows at 3,000 orders (`crates/app/src/elements_app_reclaim.rs`).
It can be longer after typing `z`: on a local revision the longest of 2,520
portions took 12.4 ms, and 99% took 4.7 ms or less (exploratory).

Clearing z before and after the held work is dropped, pr756, 3,000 orders:

| clear | instructions | cycles by round, M |
|---|---|---|
| after the drain | 1535.52 M | 1133 / 1130 / 1121 |
| before it | 1531.79 M | 1127 / 1123 / 1124 |

Clearing before the drain costs 0.2% fewer instructions than clearing after
it, and the cycles of the two overlap. A local revision had shown the
earlier clear 16 M instructions dearer (exploratory); that does not repeat
here.

### Skipping the removal passes

These controls ask whether the time goes with a pass when its work is not
done. `controls.patch` skips the main per-node step of a pass and leaks
what it would have freed. The `controls` build is `pr756` with that patch.
Its checks cost 2.1% more instructions even when nothing is skipped, so the
skips are compared with that build. The controls are measuring stubs, not
candidate changes: the page is wrong after them.

- `vacate`: a removed layout box stays in its slot; only its key and child
  list are taken.
- `paint`: a removed box's kept paint is not dropped, nor the old paint of
  the few boxes painted again.
- `dom`: a removed node's focus check, accessibility note and style
  bookkeeping are skipped.
- `owner`: a removed row's signals, effects and owner are not disposed.

Removal passes skipped, `controls` build, type z, 3,000 orders (cycles: median of the rounds, and each round's difference):

| skipped | instructions | difference | cycles | difference by round, M |
|---|---|---|---|---|
| nothing | 230.03 M |  | 218.91 M |  |
| vacate | 195.51 M | -34.5 M | 185.58 M | -32.9 / -31.7 / -35.1 |
| paint | 209.13 M | -20.9 M | 194.56 M | -24.3 / -20.1 / -30.3 |
| dom | 206.62 M | -23.4 M | 205.41 M | -13.5 / +13.5 / -21.9 |
| owner | 208.37 M | -21.7 M | 191.14 M | -22.9 / -28.4 / -29.6 |
| paint,dom,owner | 162.64 M | -67.4 M | 149.97 M | -66.5 / -66.5 / -71.9 |

- No single pass holds the cost. Each control removes 9% to 15% of the
  instructions.
- With paint, document and owner teardown all skipped, 162.6 M of 230.0 M
  instructions and 150.0 M of 218.9 M cycles remain. Removing those three
  passes entirely would not halve the update.
- `vacate`, `paint` and `owner` save cycles in all three rounds. `dom` does
  not: its difference changes sign, so its 23.4 M fewer instructions are not
  shown to save time.

## Times (archived)

Both sets were taken on one machine at 3,000 orders and 144 Hz with
gui-bench's runner and a virtual compositor. A response runs from the
compositor sending the key to the commit of the first frame whose pixels
change in the order rows, plus the report's median GPU time after that
commit. The wait for the refresh is left out. The rules were written
before the sessions ran. `scripts/retention-study/timed.py` applies them to
the samples and prints both tables. Each value is the median over
sessions, with their range.

### Against five frameworks

One sitting of 52 sessions. The Vapors build, 4862c3b5, is a local commit:
pull request 756 plus three further changes. So this shows where that build
stood and says nothing about main.

| key | operation | against | vapors-4862c3b5 ms | the other ms | vapors-4862c3b5 is |
|---|---|---|---|---|---|
| z | typing | egui | 62.06 (60.60 to 64.03), n=22 | 4.70 (4.67 to 4.74), n=8 | slower |
| z | typing | gpui-kit-tuned | 62.06 (60.60 to 64.03), n=22 | 21.87 (21.56 to 22.19), n=5 | slower |
| z | typing | iced | 62.06 (60.60 to 64.03), n=22 | 29.94 (29.54 to 31.09), n=6 | slower |
| z | typing | iced-tuned | 62.06 (60.60 to 64.03), n=22 | 31.47 (30.81 to 31.63), n=4 | slower |
| z | typing | lorelei | 62.06 (60.60 to 64.03), n=22 | 6.01 (5.94 to 6.11), n=4 | slower |
| z | clearing | egui | 237.75 (233.10 to 241.51), n=22 | 83.98 (83.08 to 85.02), n=8 | slower |
| z | clearing | gpui-kit-tuned | 237.75 (233.10 to 241.51), n=22 | 287.10 (284.58 to 289.40), n=5 | faster |
| z | clearing | iced | 237.75 (233.10 to 241.51), n=22 | 71.25 (71.00 to 72.21), n=6 | slower |
| z | clearing | iced-tuned | 237.75 (233.10 to 241.51), n=22 | 71.34 (70.88 to 76.85), n=4 | slower |
| z | clearing | lorelei | 237.75 (233.10 to 241.51), n=22 | 70.44 (70.01 to 72.96), n=4 | slower |
| n | typing | egui | 69.19 (67.13 to 72.84), n=18 | 24.19 (23.95 to 24.66), n=4 | slower |
| n | typing | gpui-kit-tuned | 69.19 (67.13 to 72.84), n=18 | 126.56 (125.33 to 127.79), n=2 | faster (under 4 sessions) |
| n | typing | iced | 69.19 (67.13 to 72.84), n=18 | 62.48 (60.23 to 64.88), n=5 | slower |
| n | typing | iced-tuned | 69.19 (67.13 to 72.84), n=18 | 64.14 (61.58 to 66.34), n=4 | in the noise |
| n | typing | lorelei | 69.19 (67.13 to 72.84), n=18 | 26.78 (26.62 to 27.78), n=4 | slower |
| n | clearing | egui | 166.71 (161.82 to 170.70), n=18 | 71.07 (70.41 to 71.59), n=4 | slower |
| n | clearing | gpui-kit-tuned | 166.71 (161.82 to 170.70), n=18 | 279.18 (277.66 to 280.71), n=2 | faster (under 4 sessions) |
| n | clearing | iced | 166.71 (161.82 to 170.70), n=18 | 84.51 (81.59 to 85.55), n=5 | slower |
| n | clearing | iced-tuned | 166.71 (161.82 to 170.70), n=18 | 88.05 (84.77 to 90.05), n=4 | slower |
| n | clearing | lorelei | 166.71 (161.82 to 170.70), n=18 | 63.29 (62.63 to 64.57), n=4 | slower |

- The rivals are gui-bench's apps at f0644e8. Newer versions were not
  tested. Lorelei draws on the CPU, so it has no GPU time. "Tuned" apps
  are gui-bench's variants of the same framework.
- In these sessions egui's key-to-commit time for typing `z` was 1.6 ms
  and Vapors' 55.3 ms (medians over the edits of all scored `z` reports), so
  almost all of the gap comes before the commit.
- Only 2 of gpui-kit-tuned's sessions have a scored `n` report, under the
  4 a side that a definitive result needs.

### Main against a local stack

A separate sitting of 16 sessions in A B B A order. bef198ec is main.
6080d823 is a local commit: bef198ec, pull request 756 and the unpublished
changes that followed it. The difference belongs to the whole stack; the
sessions cannot say which commit gives it.

| key | operation | against | vapors-bef198ec ms | the other ms | vapors-bef198ec is |
|---|---|---|---|---|---|
| z | typing | vapors-6080d823 | 106.39 (103.48 to 108.08), n=5 | 49.31 (48.18 to 50.66), n=8 | slower |
| z | clearing | vapors-6080d823 | 364.21 (359.85 to 369.00), n=5 | 216.32 (214.67 to 221.17), n=8 | slower |
| n | typing | vapors-6080d823 | 102.48 (99.97 to 105.27), n=5 | 62.43 (60.69 to 63.95), n=7 | slower |
| n | clearing | vapors-6080d823 | 175.33 (172.55 to 180.87), n=5 | 158.55 (154.50 to 161.09), n=7 | slower |

Screenshots at rest, with each key typed and with `n` cleared were
byte-identical in all 16 sessions. The one taken after clearing `z` still
showed the empty list in 4 sessions, three of bef198ec and one of 6080d823:
it is taken after 300 ms without a new frame, and the clear can take longer.
In separate untimed runs, 40 cycles per build and key, the screenshot 2 s
after each clear was byte-identical between the builds.

### What was left out

Every report is in `*-reports.csv` with its state. `disturbed` means a
background process of the machine used more than 2 CPUs during a measured
iteration; `invalid` means the runner found output wakes over 2 ms late.
The first sitting was planned as four rounds of 8 sessions. Under a rule
fixed before it began, 5 more blocks of 4 were added for frameworks with
too few scored sessions: 2 for egui, 1 for iced and 2 for gpui-kit-tuned,
each with 2 Vapors sessions. It was paused for 15 minutes after session 8,
between rounds. That is why the number of sessions differs by framework.

Against the frameworks 271 of 520 reports were scored, 161 were disturbed
and 88 invalid; in the second sitting 50 of 160 were scored, 58 disturbed
and 52 invalid. The share scored differs by build: 98 of 220 for Vapors and
45 of 80 for egui in the first, 15 of 80 for bef198ec and 35 of 80 for
6080d823 in the second. No session was dropped, and no session reported an
error, a skipped step or a timeout.

## Tried, and what came of it

The labels are those above. A row that is only on a local revision is
exploratory.

| idea | result | label |
|---|---|---|
| Drop removed nodes and disposals after the present ([pull request 755](https://github.com/tomyan/vapors/pull/755)) | On a click that hides 750 of 3,000 rows, 8.6 M instructions leave the click and 8.9 M are done after the present. The work moves; it does not shrink | on main; the figures are the pull request's and are not repeated here, so exploratory |
| Vacate freed boxes in place ([pull request 756](https://github.com/tomyan/vapors/pull/756)) | Typing `z` takes fewer instructions at every size (`pr756` against `main` above); clearing is unchanged | reproducible; the pull request is open |
| Call a row's constant `style:` and `class:` bindings directly instead of through an effect | Ten effects a row became five. Typing `z` at 3,000 orders fell 5.4% in instructions and clearing 2.0%, both against 6080d823 | exploratory |
| Make boxes cheaper to drop | **Explains part of the cost.** On a local revision the `vacate` control removed 29% of the layout teardown's cycles; the rest was work per slot: keys, the free list and lanes. On `controls` it removes 15% of the whole update's instructions | exploratory; the control is repeated above on `controls` |
| Skip the drop of each box's kept paint | **Two revisions disagree.** On a local revision it saved 21 M instructions and no cycles, in one recording each. On `controls` it saves 20.9 M instructions and 20 to 30 M cycles in three rounds (above). The idea that the cost only moves to later passes is not supported on the public commit | exploratory; repeated above on `controls` |
| Remove and create rows in bulk from compiler-generated code | **A small gain on removal and none on creation.** A prototype took the bulk path for every row that `z` removes or puts back and kept today's order of cleanups. Typing `z` at 3,000 orders fell from 153.2 M to 148.2 M instructions, 3.3%, and clearing changed by 0.1%, less than it varies between runs. Both are against a local revision that already holds other changes. It still disposes each row and frees each node one at a time | exploratory |
| Build only the boxes that remain, and release the removed ones after the present | **The largest cut here, when nearly every row goes.** Typing `z` at 3,000 orders fell from 130.9 M to 59.5 M instructions and from 123.7 M to 55.6 M cycles; at 1,000 orders, from 45.3 M to 23.0 M instructions. The update's time fell from 34.4 to 15.3 ms, and from 11.1 to 5.2 ms. It costs more work after the present and more memory (below). Counted with a different harness from the row above, so the two are not comparable | exploratory |
| Skip all three of paint, document and owner teardown, and free nothing | **A bound, not a design.** About 92 M of about 170 M cycles remained, in one recording. Removal that still visits each box and paint slot in the frame keeps more than half the cost | exploratory |

Why bulk removal is constrained: a row's cleanup can observe the page
between two removals. It can dispatch an event at another row's node, or
read another row's signal. A design review listed 13 such cases, so a
bulk path has to prove that a set of rows has no cleanup and no task, or
fall back to one row at a time, as the bulk prototype does.

What building only the remaining boxes costs, at 3,000 orders, against the
revision it was built on (exploratory). Counts are medians of three
alternating rounds; the memory figures are one run of 60 rounds for each build.
Times are medians of 180 edits for each build, from 12 processes each in
alternating order, pinned to one core. They cover the edit and its style, layout
and paint, with no GPU work, so they are not comparable with the timed sessions
above:

- **Work after the present:** the release rose from 38.1 M to 63.5 M
  instructions, and from 12.55 to 21.25 ms. The clear took 179 ms with both.
  Typing, the release and the clear together fell 4%, from 1,031 M to 987 M.
- **Waiting for a release:** the release runs in calls of a fixed budget, and
  input that arrives during one waits for it. The longest of 2,520 calls rose
  from 12.4 to 21.8 ms, and the 99th percentile from 4.7 to 8.1 ms.
- **A clear before the release:** the clear's median rose 2%, from 190 to
  194 ms. The release after it rose from 28.1 to 40.3 ms, and its longest call
  from 21.9 to 28.6 ms.
- **Memory:** when the clear comes before the release, peak memory was
  340 MB against 240 MB. After 60 rounds, with nothing left to release, the
  process still held 291 MB against 240 MB.
- **Where it applies:** the prototype takes this path only when under about 6%
  of this page's rows remain. When 6% to 44% remained, it removed rows the old
  way, and the removing update's instructions were within 0.1% of before. The
  limit was measured on this page only.
- **When more rows remain:** with 31% and 44% left, the removing update's
  median cycles rose 26% (157 M to 198 M) and 29% (169 M to 219 M) at equal
  instructions, though one round in three matched the old values. With 6% and
  12.5% left the medians fell. No cause was found. The rise at 44% did not show
  in time: 46.4 ms became 47.1 ms. Five of the six alternating blocks were 2% to
  4% slower and one was 1% faster. The 31% case was not timed.

Two earlier versions did worse in some cases. One took the new path whenever
under about half the rows remained: with 44% left, the removing update rose
from 174.7 M to 342.9 M instructions. The first did not keep the old lists'
capacity, and the next clear cost 20.5 M more in its one recording.

## Related work

- **egui** is the immediate-mode comparison above. Its README also names
  the cost of the design: long scroll areas "can be slow, as the content
  needs to be laid out each frame", and it advises laying out only the
  part in view. The counts show both sides: the pass that hides every row
  is cheap, and each pass that shows them pays for all of them again.
- **Medea** ([Conflict-Driven Synthesis for Layout Engines, PLDI
  2023](https://doi.org/10.1145/3591246)) generates incremental layout
  engines from a specification of the layout, and was evaluated on a
  fragment of HTML layout. Its subject overlaps with one of the four
  structures here, layout. Its abstract does not mention the lifetime of
  nodes, signals or paint. Only the abstract was read, so this is no claim
  about what the paper leaves out.
- **Slint** compiles `.slint` files to Rust code in a build script
  ([`slint_build::compile`](https://docs.slint.dev/latest/docs/rust/slint_build/fn.compile)),
  as Vapors does for `.wisp` files. Generating UI code at build time is
  therefore not new here.

This study makes no claim of novelty. Work on lifetime and region
inference, which bears on freeing a group of objects at once, was not
surveyed.

## Reproduce

Needs Linux with perf events (`kernel.perf_event_paranoid` 2 or lower) and
a CPU whose counters the kernel exposes, `git`, `cargo` through rustup,
`patch`, `tar`, `python3`, `taskset` if `--core` is given,
and about 4 GB of disk. No GPU or display is used. From a clone of this repository:

```
scripts/retention-study/run.py <new dir>
python3 -I scripts/retention-study/tables.py <new dir>/runs.txt \
  --against docs/perf/automatic-retention-2026-12-21/vapors-runs.txt
python3 -I scripts/retention-study/timed.py docs/perf/automatic-retention-2026-12-21 rivals
python3 -I scripts/retention-study/timed.py docs/perf/automatic-retention-2026-12-21 builds
```

`--against` exits 1 unless every work count is equal and every instruction
count is within 1% of the recorded one. On another CPU model the
instruction counts can move by more, because libc chooses its copy routines
by CPU; the work counts should not. Cycles are printed and not compared.
`--quick` runs 1,000 orders a few times to check a machine; its output does
not match the recorded runs.
The recorded run took 15 minutes, with other builds running and part of
its own cached.

The kit builds the binary that `cargo xtask microbench` runs
(`docs/perf/microbench.md`, layer 2), from pinned commits rather than the
tree, because main has no search scenarios yet. Once pull request 756 is
merged, `cargo xtask microbench` counts `search-type` and `search-clear` on
any change.

The timed sessions and the egui counts are not reproducible from public
sources for now. The benchmark
([gui-bench](https://github.com/zortax/gui-bench) at f0644e8), its
compositor ([fakeland](https://github.com/zortax/fakeland) at 149738c),
[Lorelei](https://github.com/philocalyst/lorelei) at 17635c1 and the Vapors
app (`crates/gui-bench-app`, binary `vapors-bench`) are public. The changes
made to gui-bench, the scripts that ran and judged the sessions, and the
Vapors builds 4862c3b5 and 6080d823 are not. `timed.py` applies the same
rules to the samples kept here.

### Setup of the recorded runs

| | |
|---|---|
| CPU | Intel Core i5-10500T, one core pinned with `--core 4` |
| kernel, libc | 6.12.107+deb13-amd64, glibc 2.41 |
| rustc | 1.99.1 (58cf8f9c3 2026-10-13), from the repository's `rust-toolchain.toml` |
| `main` | bef198ecb8d272876c4b48a09948abd485cc6f9c with `crates/gui-bench-app` of d39142ce; binary sha256 `ba3c54e03117...` |
| `pr756` | d39142cefa825df73bbcf9bcc6d74e71d8e2e4dc; binary sha256 `7e88ac6478ee...` |
| `controls` | `pr756` with `controls.patch`; binary sha256 `186c2b7cc105...` |
| spread | instructions within a process: under 0.5%, except the drain, where one slow run in five gave 4.4% at 3,000 orders and 13% at 10,000 |

Other work was running on the machine. A build in another directory gives
another hash, because the binaries hold their source paths.

| file | what it is |
|---|---|
| `scripts/retention-study/run.py` | builds and counts |
| `scripts/retention-study/measure.patch` | adds to the microbench: which key, which event, the drain, one scenario alone |
| `scripts/retention-study/controls.patch` | the skipped removal passes |
| `scripts/retention-study/tables.py`, `timed.py` | make the tables here |
| `vapors-runs.txt` | each counted process's settings and output, unedited. A run with `event=cycles` holds cycles in its `instructions_*` fields. The wall times were taken outside a timing window and are not used |
| `rivals-*.csv`, `builds-*.csv` | the timed sessions: each report's state, and each iteration's GPU time and six key-to-commit times in ms. `strict` is the state used here; `per_iteration` and `iterations_kept` come from a second rule that scores single iterations, and are not used |

## Limits

- One machine, one page, one list, and a key at a time.
- Instructions are not time. Cycles are printed for the controls because a
  pass can save instructions and no time; they move with load and memory
  layout, and nothing here rests on a cycle difference smaller than the
  spread between rounds.
- The headless counts leave out the GPU and the present. For the timed
  Vapors build the GPU adds about 6.7 ms and for egui about 3.1 ms, pooled
  over typing and clearing, so neither is specific to typing.
- The kit's process prints the median, least and greatest of its runs, not
  each run.
- egui's counts cannot be repeated from this repository, and `n` was not
  counted for it.

## How this was done

AI agents did the work: they proposed the hypotheses, wrote and ran the
probes and controls, wrote this study and its kit, and reviewed each
other's changes. A coordinating agent set the scope of each piece and
decided what was claimed. The maintainer asked for the research, set the
rules it ran under and asked for it to be recorded here. A review by
another agent is not an independent replication, and nobody outside the
project has repeated these results.
