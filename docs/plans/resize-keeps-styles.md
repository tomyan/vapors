# A window resize keeps the styles no viewport read made

Status: slice 1 built, 2026-12-05 (entry 224); slices 2 and 3 are plans.
Read tracking with a conservative fallback was chosen on 2026-12-04
(section 4), and the one addition to `vapors-css`'s public items (section
4.3) was approved on 2026-12-05.

## 1. What was measured

From gui-bench `results/entry-224-resize/README.md`: Vapors 0f7829f6 against
zgui 5bb43875, the dashboard's Overview at 3000 rows, fakeland's
`resize-storm` (62 configures in 1 s from 640x480 to 1200x800).

- A Vapors frame of the storm takes about 525 ms; a zgui frame about 63 ms.
  The benchmark's 780 ms against 96 ms is about 1.5 frame times in both.
- The main thread is on-CPU for 97% of the frame. The GPU fence is 10.9 ms
  per frame.
- Of the frame: box rebuild outside Taffy 32.4%, paint rebuild 29.8%,
  restyle 8.0%, Taffy's solver 7.3%, layout callbacks 5.9%, style checks
  5.2%, placement 4.6%. Text shaping and measurement: 0 samples.

The files on this path had no diff between 0f7829f6 and `origin/main`
dd7f1eb4, apart from 2 lines in `update.rs`.

## 2. The cause

Before slice 1, `Document::restyle` (`crates/elements/src/restyle_pass.rs`)
started from nothing whenever the viewport differed from the kept one:

```rust
let fresh = self.dirty.all || self.kept.as_ref().is_none_or(|k| k.viewport != viewport);
```

`Viewport` is width, height and scale. After a size change every kept style
was gone, so `restyle_one` found no old style, reported each element changed
and marked its box. `KeptBoxes::rebuild` then built every box, every slot
was in `Rebuilt`, and placement, paint and the style checks visited every
box.

A computed style reads the viewport size in two places in `vapors_css`:
`@media` size and orientation features (`cascade/media_eval.rs`) and `vw`
and `vh` lengths (`value/length.rs`). `@container` rules never hold today
(`css_element.rs`: `container_size` is `None`). The dashboard uses neither.

## 3. The slice

A size-only viewport change keeps `Kept` when no style kept in it read the
viewport size (`Kept::stale_at`). The update then restyles what is marked,
builds what is marked, and lays out from the root at the new size as every
update does (`lay_out` calls `compute_root_layout` with the viewport's
size, and kept boxes hold their Taffy caches).

| viewport change | styles |
|---|---|
| none | kept, as today |
| scale, with or without size | fresh, as today |
| size, and a kept style read the viewport size | fresh, as today |
| size, and no kept style read it | kept; `kept.viewport` takes the new size |

Not in this slice:
- restyling only the elements whose style read the viewport;
- keeping styles when a `@media` condition is read and its answer is the
  same at both sizes;
- layout and paint work after the styles are kept. The tests print those
  counts; the next slice is chosen from them.

### What must not change

After any viewport change, every computed style, every box, the display
list, the clips and the hits must equal what the same document gives when
it forgets everything kept and updates from scratch at that viewport. That
fresh update is what the Chromium fixtures hold. On a resize Chromium
evaluates media queries again, recomputes styles that use viewport units
and lays out at the new size; a change of device pixel ratio also evaluates
`resolution` queries again. The slice gives those same results and skips
only work whose result is the same. The tests compare with
`tests/support/oracle.rs` (`assert_matches_full`).

## 4. Read tracking

### 4.1 What counts as a read

- A `@media` size, aspect-ratio or orientation feature evaluated against
  the viewport, whatever it answers. A false `(min-width: 500px)` at 400 px
  is a read: a resize can make it true.
- A `vw` or `vh` length resolved to px. This is the one resolver
  (`Length::to_px`), so sheets, compiled sheets, `style` attributes and
  custom properties substituted by `var()` are covered alike.
- Bound styles (`Dom::bind_style`) carry px lengths and colours only
  (`BoundValue`), so a binding cannot read the viewport.

A rule's conditions are evaluated before its selector is matched
(`collect.rs`: `consider_rule`), for every rule in the element's buckets, so
an element reads a condition even when the selector then fails. A rule in no
element's bucket is never evaluated and is not a read; it cannot match
after a resize either. A feature skipped by short-circuit (the width in
`(min-resolution: 2dppx) and (min-width: 500px)` at 1x) is not a read; only
a scale change can make it matter, and a scale change is fresh.

### 4.2 Where the evidence is kept, and the fallback

`Kept` holds one flag, `read_viewport_size`: a restyle since the last fresh
one read the viewport size. Every restyle pass ORs its reads into it;
nothing clears it but a fresh restyle, which starts a new `Kept`. So:

- a read made at the first update is remembered through later restyles
  that read nothing (another element's class change, a keyed element that
  only takes a shared style);
- an element that gains a match, a `vw` attribute or a `vw` custom
  property sets the flag in the restyle that computes it;
- an element that loses its only read leaves the flag set. The next size
  change is fresh, which is correct and costs one full restyle; the flag
  is clear after it.

The fallback is fresh, as before, in each of these:
- the scale changed;
- the flag is set;
- `dirty.all` (a sheet added, a failed update, `forget_kept`).

Debug builds also run the whole-document comparison (`restyle_check.rs`)
on every update that keeps styles across a size change, outside the
tracking, and panic on a difference, naming both sizes, the fix if the
style read the size, and how to reproduce. The comparison covers every
element, so the message gives its reasons as candidates
(`restyle_check_tests.rs` makes it panic after a kept size change). Other debug-only
computations (`check_shared`) run inside the tracking; they compute a
style already computed and tracked under the same `Kept`, so the flag is
the same in debug and release.

Not guarded in release: `Environment` and `Context` keep the size in
public fields, so a new reader that does not call `viewport_reads::note`
leaves a stale style after a resize, and only that debug comparison
catches it; a used style that came to read the size would pass even that.
`viewport_reads.rs` declares this and what would retire it.
Latent, and older than this slice: `set_primary_input` marks nothing, so
called after a first update it would leave `(pointer)` and `(hover)`
styles stale; before this slice the next resize restyled them by the way.
Its one caller, `ElementsApp::start_on` on the web
(`crates/app/src/elements_app_start.rs`), runs it as its first step, before
the document's first update, and refuses a start after a frame, so no app
reaches it. Raised as a separate item.

`focus_style.rs` computes a chain's styles outside a restyle from
`kept.viewport` and keeps none of them; it reads the new size once
`kept.viewport` is set.

### 4.3 The public boundary

No existing public item needs to change: `Environment`, `Context`,
`Length::to_px`, `Cascade::compute` and every `vapors-elements` item keep
their signatures and derives. Putting the record in `Environment` or
`Context` was rejected for that reason: both are public `Copy`, `PartialEq`
structs built with struct literals in `vapors-css`'s tests and example and
in `vapors-elements`.

The elements crate must learn of the reads from `vapors-css`, and that
needs one new public function there,
`vapors_css::cascade::tracking_viewport_reads`
(`crates/css/src/viewport_reads.rs`):

```rust
/// Runs `work` and reports whether it read the viewport size.
pub fn tracking_viewport_reads<T>(work: impl FnOnce() -> T) -> (T, bool)
```

The record is a private thread-local in `vapors-css`, written by the media
evaluator and by `to_px`. Scopes nest: an inner scope's read is also the
outer's, and a scope that unwinds leaves the next one clean
(`crates/css/tests/cascade_viewport_reads.rs`). `vapors-css` is
`publish = false`.

Without that addition the only route is a static scan of sheets, compiled
sheets and inline styles in `vapors-elements`: three places to answer, and
one missed is a stale style with no failure. It was not chosen.

## 5. Tests

In `crates/elements/tests/`, on `support/resize_page.rs`; each ends by
holding the document against its own fresh update at the target viewport
(`oracle.rs`: border boxes, computed styles, the display list, clips, a
hit grid, focus and selections; not used styles or a11y).

`resize_keeps_styles.rs`, red before the change (every element restyled,
every box built):
- a width change, a height change and both restyle 0 elements and build 0
  boxes, one at a time and as a chain on one document;
- wrapped text takes more lines when narrower;
- a class change with a size change restyles that subtree only;
- a `@media` rule in no element's bucket keeps styles.

`resize_viewport_styles.rs`, guards:
- `(min-width)` across and back, `(max-height)`, `(orientation)`;
- a width behind a false resolution test, then a scale change;
- `vw` in a sheet, `vw` through a custom property, a `vh` font size
  inherited as px;
- a scale change alone, with a size change, and after kept size changes
  restyles and builds everything; `(min-resolution)` applies.

`resize_kept_edges.rs`: an insert in the update that resizes (red before
the change), a resize after a restyle that failed, and two documents
restyled in turn on one thread.

`resize_style_evidence.rs`, guards:
- a match gained under a false condition, under a true one, and in the
  same update as the resize;
- a read remembered through restyles that read nothing;
- a match lost; lost and gained again;
- a `style` attribute that gains and loses a `vh` length;
- a custom property set to `vw` after the first update;
- an element added with a `vw` width.

`resize_keyed_styles.rs`:
- bound px heights kept across a size change, and a bound height set with
  a size change restyles one bar (both red before the change);
- `vw` in a compiled sheet follows the width on every bar of a shared
  style, and on a bar that only took the shared style (guards).

`crates/gui-bench-app/src/tests/resize_counts.rs`: the dashboard through
929x645, 929x800 and 1200x800 at 30 and at 300 rows: 0 restyled and 0
built at each step at both row counts, the whole `UpdateCounts` of each step
printed, and the first and last row and a cell against a dashboard first
shown at that size. Its red run at 300 and 3000 rows was the instrumented
resize entry 224 proposed; the 3000-row run is not kept as a test (22 s),
and adding a test to that file that calls `storm(3000, ..)` reproduces it.

Not tested: a resize over a compiled key with analysed winners
(`Winners::Compiled`), `position: fixed`, aspect-ratio at the elements
level, and a11y bounds after a kept resize. Scroll containers are resized
by `resize_event.rs`, which the debug layout, placement and paint
comparisons run under.

The guards were proven by breaking what they guard and restoring it: styles
kept on every size change, only conditions that hold recorded, the flag
overwritten each pass, the scale ignored, an inner scope's read not passed
out, a scope that does not give the outer its flag back, a scope that does
not start clean. The commit says how many tests each failed. In a debug build the
restyle comparison panics before a guard's own assertion.

Run:

```
cargo nextest run -p vapors-css -p vapors-elements -E 'test(/cascade_viewport_reads|resize_(keeps|keyed|viewport)_styles|resize_style_evidence|resize_kept_edges/)'
cargo nextest run -p vapors-gui-bench-app -E 'test(/resize_counts/)' --no-capture
```

### 5.1 Counts measured (2026-12-05, test profile, 3000 rows)

`resize_counts` printed these with 3000 rows, before the change (dd7f1eb4
with the tests) and with it (the change on dd7f1eb4). Before, the three steps differ only in `boxes_laid_out`
(42,213, 42,205, 42,213).

| count | before, every step | 929x645 | height only, 929x800 | width only, 1200x800 |
|---|---|---|---|---|
| `elements_restyled` | 39,207 | 0 | 0 | 0 |
| `boxes_built` | 54,254 | 0 | 0 | 0 |
| `layout_calls` | 153,654 | 150,417 | 34 | 150,349 |
| `boxes_laid_out` | 42,205 to 42,213 | 33,095 | 10 | 33,081 |
| `lanes_declined` | 39,152 | 33,068 | 6 | 33,056 |
| `boxes_placed` | 54,254 | 18,120 | 10 | 18,108 |
| `boxes_painted` | 54,254 | 3,077 | 8 | 3,076 |
| `scene_items_built` | 30,185 | 3,070 | 7 | 3,069 |
| `clips_redone` | 54,254 | 3,147 | 71 | 3,147 |

At 300 rows the same counts are a tenth plus a constant (3,395 laid out,
377 painted on the first step). The 3000-row run took 22 s.

No frame time was measured: these are counts from a test build, not the
benchmark.

## 6. Slices

1. This one: styles kept across a size-only change when no kept style read
   the viewport. Value: the dashboard's resize no longer restyles or
   rebuilds (5.1); in entry 224's profile restyle, style checks and box
   rebuild were 46% of the frame and paint 30%.
2. Layout of a width change, out-of-flow boxes (section 7; entry 236).
   Closed unmerged on 2026-12-05 (#674, Tom, entry 237): 7.5.
   Before it a width change made about 150,000 layout calls and laid out
   33,000 boxes, 11 per row, where one box per row changes width.
3. Later: a size change that a style did read restyles only the elements
   that read it; a condition whose answer is the same at both sizes is not
   a reason to restyle.
4. Not started, layout: on a width change the `.orders` lane builds its
   tree again leaf by leaf though no leaf changes (7.6% of the main
   thread's samples in entry 235's profile), and a row with no in-flow
   child runs Taffy's block algorithm (10.1%). It also lays every row
   out twice in one update: the container's size query finds the lane
   written with another share and answers aside, on a lane it throws
   away (`lane_aside.rs`), and the layout that follows fills the lane
   again, with another parent height, so Taffy's one kept layout per box
   misses both times (seen in entry 236: 2 boxes laid out per row).
5. Not started, platform, and not layout: `vapors_platform` configures
   its surface on every size (`crates/platform/src/surface.rs`), and
   wgpu-hal's Vulkan swapchain release waits for the device to be idle.
   In entry 233's 3000-row trace the main thread is off the CPU for a
   median 10.5 ms after each commit, until the GPU has finished the frame
   before; at 300 rows that wait takes a 10.8 ms frame past the 16.7 ms
   between configures. Evidence:
   `~/projects/gui-bench/results/entry-235-width-profile/README.md`,
   section 3. No slice here edits the platform.

The one-tree work (`one-tree.md`) is not touched: the change is in the
restyle freshness test, and `Kept.scene` is kept or replaced with the rest
of `Kept` as today.

## 7. Slice 2: an out-of-flow box keeps its answer across a width change

### 7.1 What is missed

Entry 235 (`~/projects/gui-bench/results/entry-235-width-profile/`): in
the 3000-row profile after slice 1, 37.8% of the main thread's samples are
Taffy's out-of-flow layout of each order row's five absolute cells. A row
changes width with the window. Taffy asks each cell with the row's padding
box as `parent_size` and the row's width less the cell's `left` as the
available width, and its cache key holds both, so every cell misses and
asks its children with a new available width in turn. A cell at a px
`left` with content narrower than its row answers the same at any such
width.

### 7.2 The rule

In `BoxTree::lay_out`, before Taffy's cache is read. An ask is answered as
an earlier ask of the same box (`LayoutBox::asked`, which already records
each way a box was asked since its cache was cleared, and what it answered
a size query) when all of these hold:

1. The box is `position: absolute` or `fixed`, has no natural size and no
   `aspect-ratio`, and exactly one of its `left` and `right` is set, in px.
2. Its `width`, `height`, `min-*`, `max-*`, `padding`, `border`, `margin`,
   gap and `flex-basis` hold no percentage and no calc, and no box below
   it holds one in those or in its insets.
3. The earlier ask differs from this one in the available width and the
   parent width only, and both available widths are definite.
4. The earlier ask is evidence for this one:
   - a layout (both dimensions known): no more is needed, as a box of a
     known size is laid out without reading the available width;
   - a size query: the two available widths are equal, or the earlier
     answer is the box's max-content width and that width fits both
     available widths.

The max-content width is asked for, once: the same query at a max-content
available width and no parent width (the probe), which is the same at
every width of the containing block, so Taffy's cache keeps it and the box
records it like any ask. It is made only when a record could be evidence,
so a box laid out once is never probed. The first width change after a
box's cache is cleared therefore lays the box out once more (2 boxes per
row on the test page, 1 from the next change on).

An earlier design took "the answer was narrower than the width given" as
evidence, with no probe. The review of #674 disproved it: text that
wrapped answers its widest line, and a wrapping flex row with padding its
longest line plus the padding, both under the width they were given, so a
cell first shown narrow stayed wrapped when its row widened
(`tests/resize_oof_widen.rs`).

Anything else is asked as before: a percentage or calc anywhere in 1 or 2,
both insets or neither, a replaced box, a box whose answer is not its
max-content width or was given without room for it, an indefinite
available width, a box asked more ways than it records
(`asked_overflowed`), and a height that changed (the key's other axis is
left alone). A box asked this way notes nothing new: its record stays the
earlier ask.

A limit that persists: a box asked without evidence records each new
width (a size query and a layout), and after 16 records it records
nothing until its cache is cleared (`tree_cache.rs` `ASKED_LIMIT`), so
the rule stops covering it. A cell that does not fit its row through 8
widths of a drag is then laid out on every later width, with room or not.

No public item changes and Taffy is not patched. The rule is off in the
debug check's fresh layout (`layout_check.rs`), as lanes are, so every
debug update compares a layout that used it with Taffy asked plainly.

### 7.3 What it rests on

Two properties of Taffy 0.15.1, read in its source and held by the tests,
not proven:

- a box that answered its max-content width at one definite available
  width, with room for it, answers it at any other with room
  (`compute/flexbox.rs` `determine_container_main_size`, the definite
  branch; `compute/block.rs`; a leaf's text);
- a layout with both dimensions known reads the available width and the
  parent size only to resolve the box's own percentages.

`the_rule_was_read_against_this_taffy` fails when the workspace no longer
pins Taffy 0.15.1, and names both.

### 7.4 Tests

Red before the change (b66a829f):

- `crates/elements/tests/resize_oof_reuse.rs`: a width change lays out one
  box per row more (the row), counted as the difference between pages of
  12 and 4 rows, for a cell at a px left, at a px right, of a px width, of
  text, and a fixed one; through a drag; and a part changed after a kept
  width change is laid out. Added with the probe (fc160e03, b20b2b32),
  not red at b66a829f: the first change lays out 2, and a cell is not
  laid out when its row has room again. Each is held
  against the same document updated from scratch (`oracle.rs`).
- `crates/gui-bench-app/src/tests/resize_counts.rs`: the dashboard
  narrowed from 1200 to 1100 px lays out 540 boxes more at 300 rows than
  at 30, where a width change made it 2,970: each row twice and no cell.
  The test was first written to want 270; the green run showed the row
  itself laid out twice in one update (slice 4), and the test now says so.

Red against the first design (115c46f7), from the review:

- `crates/elements/tests/resize_oof_widen.rs`: a block cell of wrapped
  text, a wrapping flex cell with padding and a column cell of wrapped
  text, each first shown 100 px wide and widened, and one widened step by
  step; each against a fresh update.

Guards, green before and after:

- `crates/elements/tests/resize_oof_fallback.rs`: each fallback of 7.2 lays
  out more than the row and matches a fresh update; a cell that does not
  fit wraps as a fresh layout does, narrowing and widening.
- `crates/elements-corpus/fixtures/positioned_cells.wisp`, against
  Chromium's boxes at four widths, the narrowest first
  (`tests/corpus.rs`), and `tests/corpus_resized.rs`: one document taken
  through every viewport of each fixture that has several, in order and
  back, against Chromium's boxes at each.

On the dashboard the rule does not cover a cell while its row is narrower
than the cell reaches: the status cell (left 440 px) and the progress cell
(left 600 px) are laid out again while the window is under about 808 and
1,008 px wide.

### 7.5 Why it was closed

#674 was closed unmerged at b20b2b32; the branch
`elements/e236-oof-width-reuse` is kept. Two independent reviews each
found documents for which the rule gives a layout Taffy asked plainly does
not. Debug builds panic in the fresh-layout check; release builds would
show the wrong layout.

Against the first design (the answer was narrower than the width given):

- a block cell of wrapped text answers its widest line, under the width
  it was given, and stayed wrapped when its row widened;
- a wrapping flex row with padding answers its longest line plus the
  padding, likewise.

Both are tests in `tests/resize_oof_widen.rs`, red at 115c46f7.

Against the probe (the answer equals the max-content answer, with room):

- a wrapping flex row whose item has a flex basis over its content: Taffy
  sums flex bases at a definite width and content contributions at
  max-content, so the wrapped answer can equal the probe's with room;
- a column flex box with a stretched child that is itself a flex row of
  growing items: Taffy measures the child at the available width, not at
  the box's final width, so the box's height follows the available width
  while its width stays at max-content. Comparing heights as well does
  not save the rule: narrowing back reuses the answer of the wider width.

These were read in Taffy 0.15.1's source by the reviewer.
`tests/resize_oof_counterexamples.rs` holds the first as an ignored test:
run at b20b2b32's code it panics in the debug check, the cell 140 by 20 px
where a fresh layout has it 240 by 10, as the reviewer computed. The
second is described there and was not run.

What this shows: for arbitrary content, what a box answered at one
available width does not determine what it answers at another, even with
room for its max-content width at both. A rule of this kind needs a limit
on what the box may contain (text, childless boxes, block containers,
non-wrapping row flex containers), argued shape by shape and reviewed as
a design before any code. That is not started. The part both reviews
found sound, and which could stand alone, is the layout reuse: a box
asked for its layout with both dimensions known reads neither width.

What is kept from the slice: the counts and the mechanism in 7.1, which
hold; `corpus_resized.rs` and the `positioned_cells` fixture, which are
on the branch only and would serve any later width-change work.
