# Microbench: the click-filter hot paths (entry 321, action 174)

Fast local measurements of the work behind the dashboard's click-filter
interaction, so a change that makes those paths do more work fails within
minutes rather than in the next timed full-window round. The round stays
decisive for performance claims; this gives earlier, cheaper signals.

There are two layers, kept apart:

1. **Work counters, which gate.** Unit-tier tests that run in `cargo xtask
   ci`, the gate and the pre-push hook, on any machine (no GPU, no PMU).
2. **Release timings and instruction counts, which are advisory.**
   `cargo xtask microbench` (slices S3 and S4, not built yet) compares the
   base revision with the tree. It never fails ci.

## Layer 1: work counters

Run: `cargo nextest run -p vapors-gui-bench-app filter_work`.

The tests (`crates/gui-bench-app/src/tests/filter_work.rs` and
`filter_work_tests.rs`) mount the real dashboard headless, as gui-bench's
`app` scenario does. They click the "Refunded" checkbox as the benchmark's
runner does. Every fourth order from 1 is refunded, so a hide takes out a
quarter of the order rows and a show puts them back. Hide and show are
measured apart, at 80 and 160 orders.

The tests check two things, in separate tests:

- **The counts of the click's update equal pinned values exactly**, at 80 and
  160 orders. Every count is exact, so a count that falls fails just as one
  that rises does. Pinning both sizes means a count that grows with the rows
  kept, rather than the rows changed, shows as a difference between the pins.
- **Every order row's border boxes equal those of a dashboard first laid out
  in the same filter state**, at 80 orders, for the `.order-row`, `.cell`,
  `.order-avatar`, `.pill`, `.track` and `.fill` boxes. This checks layout
  and placement only, not paint. `gpu_filter_band_pixels.rs` (gpu tier)
  holds each hide and show frame to a full draw of the same state.

| count | what it is (`UpdateCounts`, `crates/elements/src/update_counts.rs`) |
|---|---|
| `rows_shown` | `.order-row` elements in the document after the click |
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
| `boxes_shifted` | moved boxes whose kept paint was shifted instead of drawn |
| `scene_items_built` | scene items paint built |

A failure prints one line per count that differs: the scenario, the
metric, the pinned value, the value seen, whether it rose or fell, and the
command to reproduce it. A count can fall because a fast path was declined
(`children_edited` 1 to 0), not only because work was saved. Repin a fall
only once the change is understood, the boxes tests pass and, for a paint
count (`boxes_painted`, `boxes_shifted`, `scene_items_built`),
`gpu_filter_band_pixels` passes too. Say in the commit which counts moved
and why.

### Pinned values (af767492, 2026-12-18)

| scenario | rows | restyled | built | layout calls | laid out | edited | declined | splices | walks | placed | painted | shifted | items |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| hide, 80 orders | 60 | 11 | 2 | 686 | 69 | 1 | 0 | 1 | 0 | 72 | 2 | 0 | 4 |
| hide, 160 orders | 120 | 11 | 2 | 1346 | 129 | 1 | 0 | 1 | 0 | 132 | 2 | 0 | 4 |
| show, 80 orders | 80 | 263 | 362 | 1019 | 567 | 1 | 0 | 1 | 0 | 371 | 92 | 0 | 55 |
| show, 160 orders | 160 | 523 | 722 | 1850 | 969 | 1 | 0 | 1 | 0 | 731 | 92 | 0 | 55 |

On main today a hide asks and places every kept row again: between 80 and
160 orders, `layout_calls` grows by 660 and `boxes_laid_out` and
`boxes_placed` by 60, for 60 more rows kept. A show restyles and builds for
the 20 more rows it puts in: `elements_restyled` grows by 260 (13 elements a
row) and `boxes_built` by 360. Its `layout_calls` grow by 831 and
`boxes_laid_out` by 402, more than the boxes it builds; that extra layout
is not explained yet. These are measurements, not targets. A change that
removes the per-kept-row work in a hide repins those counts down.

The sizes are 80 and 160 because both put the orders list in lane frames,
as the benchmark's 3000 orders do. At 40 orders a hide leaves 30 rows and
the lane is not framed (`lanes_framed` 0, damage declined `FramesMoved`),
so every moved box is painted again (553 boxes); at 44 orders and above the
lane is framed and a hide paints 2 boxes. The benchmark never meets that
40-order case, so it is not pinned.

### Noise

The counts are deterministic: 20 separate runs of one build (20 processes,
so 20 hash seeds) all passed the exact pins, a spread of 0.

### Cost to the test flow

Test profile (`opt-level = 1`, `Cargo.toml` `[profile.test]`), 12 logical CPUs: the five
tests take 0.004 s to 0.65 s each, about 1.7 s of test time together. Run
in parallel on their own, they finished in 0.60 s to 0.99 s wall time over
the 20 runs.

### Deliberate regressions (S1)

Each was applied to `crates/elements/src/layout/child_edits.rs`, run, and
reverted:

- **Show rebuilds every row:** `note_inserted` refuses the child edit, so a
  show builds the list shallow. `a_show_does_its_pinned_work_at_each_size`
  failed, naming `children_edited` 1 to 0, `children_edits_declined` 0 to 1,
  `layout_calls` 1019 to 1072 and `boxes_placed` 371 to 431 at 80 orders
  (1850 to 1971 and 731 to 851 at 160). The hide test passed. Restored: all
  pass.
- **Hide rebuilds every row:** `note_removed` refuses the child edit.
  `a_hide_does_its_pinned_work_at_each_size` failed, naming
  `children_edited`, `children_edits_declined` and `layout_calls` 686 to
  625 at 80 orders. A count can fall while the update does a different
  kind of work, which is why every count is pinned exactly rather than
  given only a ceiling. Restored: all pass.
- **Boxes check not vacuous:** comparing a hide's boxes with a fresh layout
  that has the refunded orders shown failed on `.order-row`. Restored: passes.
  That comparison also has a different row count, so a second one keeps the
  count: the fresh layout laid out again at 1200 px wide failed on
  `.order-row` (rows 992 px wide after the click, 912 px in the fresh
  layout). Restored: passes. Three breaks meant to
  leave kept rows at stale positions after a hide did not reach the boxes
  test:
  - placing only the first child in `LaneView::each_offset_from`;
  - keeping the old rect of a kept framed box in `placement_walk.rs` `put`.

  Both of those passed with unchanged counts, so that code is not on this
  path. The third, leaving a removed row in the lane tree in
  `Lane::child_removed`, was caught first by the elements crate's own debug
  check (`layout/layout_check.rs:141`), which panicked in all four
  scenario tests. So a stale-position break in vapors has not yet been
  shown failing the boxes test itself; the comparison has been shown to
  fail on same-count boxes that differ.
- **A count missing from the failure lines:** `assert_pinned` also checks
  that `Work`'s own equality agrees with the per-count lines, so a field
  added to `Work` but not to `Work::named` fails when it differs from its
  pin. Observed: `named` reading `scene_items_built` as 0, with that pin
  off by one, failed "Work::named leaves out a field of Work that differs";
  restored, passes.

## Layer 2: `cargo xtask microbench` (planned, S3 and S4)

The command will build the base revision and the tree with the `judged`
profile and print the counts above side by side with instruction counts.
It will exit non-zero when an instruction count rises above a threshold
set from the measured A/A spread; no ci step gates on it. Wall-clock
timings will be printed as advisory only. They will run on one reserved
physical core in a window the coordinator grants, never during a P2
round.
