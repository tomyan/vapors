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
2. Layout of a width change, tried from the out-of-flow boxes (entry
   236, #674) and closed unmerged on 2026-12-05: two reviews each found
   documents for which answering a box as it was asked at another width
   gives a layout Taffy does not. The analysis, the counterexamples and
   the tests are on the branch `elements/e236-oof-width-reuse` (the plan's
   section 7 there). The counts stand: a width change lays out 11 boxes
   per order row where one changes width.
3. Later: a size change that a style did read restyles only the elements
   that read it; a condition whose answer is the same at both sizes is not
   a reason to restyle.
4. The lane's size queries (section 7; entry 238): a width change asked
   every order row three times; the second ask repeated the first.
5. The layout takes the lane its size query filled (section 8; action
   70): the second ask of every row that reads no height base.
   Not started: a first layout asks each row three times, since a lane
   asks every child built in the update again at each ask
   (`a_first_layout_asks_each_row_three_times_too`).
6. Not started, platform, and not layout: `vapors_platform` configures
   its surface on every size, and wgpu-hal's Vulkan swapchain release
   waits for the device to be idle: a median 10.5 ms per frame off the
   CPU in entry 233's 3000-row trace. Evidence:
   `~/projects/gui-bench/results/entry-235-width-profile/README.md`,
   section 3.

The one-tree work (`one-tree.md`) is not touched: the change is in the
restyle freshness test, and `Kept.scene` is kept or replaced with the rest
of `Kept` as today.

## 7. Slice 4: a size query repeated at one width is answered once

Measured with `UpdateCounts::lane_children_asked`, the times a lane asked
a child and had its answer (entry 238, #675):

| per row, on a width change | before | after |
|---|---|---|
| asks, a list in a flex column (`tests/lane_size_queries.rs`) | 3 | 2 |
| boxes laid out, the same page | 2 | 2 |
| asks, the dashboard's order rows (`resize_counts.rs`) | 3 | 2 |

The content column is a flex column laid out by a lane. It asks the
orders card its height under max-content space along the column and again
under min-content space (`lane_flex_base.rs`), with one width. The card's
lane was written at the old width, so each query was answered by filling a
lane aside over every row (`lane_aside.rs`); the layout then filled the
written lane. The second query's rows were asked what the first asked:
three asks laid a row out twice, so one answered from the row's cache.

Now the total of the last lane made aside is kept for the rest of the
layout with what it was made from (the share, the height bases, the gap),
and a query made from the same is answered from it. The share is, as the
lane already relies on, all a child's leaf reads of its container; the
children are unchanged because a lane with a changed child is not
answered aside. Nothing is kept past the update.

No layout changes. Checked against a fresh update at each width, and
against Chromium: `fixtures/resized_list.wisp`, a list in a column at four
widths, the narrowest first, and `tests/corpus_resized.rs`, which takes
one document through every viewport of each fixture that has several, and
back.

The counter counts a child once it has answered. An order row's own lane
declines at its first absolute cell and Taffy lays the row out; counted
before the answer, that added one ask per row layout, and the dashboard
read 5 asks per row where the lane of the orders card makes 3.

## 8. Slice 5: the layout takes the lane its size query filled

After slice 4 a width change asked each order row twice: for the content
column's first height query of the orders card, answered by a lane filled
aside, and for the card's layout, where the written lane's share had
changed and `fill_all` built the same lane again. Both laid the row out:
Taffy keeps one layout per box and the two asks differ in one input. In
entry 238's profile at 3000 rows the second ask is 17.0 samples per
frame, of 52.9 ms of layout and 79.6 samples a frame
(`~/projects/gui-bench/results/entry-238-lane/README.md`).

### 8.1 The two asks' inputs

A block lane's child is asked (`lane_block_child.rs`) with constants, the
child's own style, the share (`known_dimensions.width`, `parent_size.width`,
the available width, the block context) and the height bases
(`parent_size.height`, and `known_dimensions.height` for a percentage
height). At one share the two asks differ in the height bases alone. A
child whose style reads none (`reads_heights`: no percentage or calc in
`height`, `min-height`, `max-height`, nor in `top` or `bottom` when
`position: relative`) has the same leaf and the same layout from both.

The lane already relies on this: when the height bases change and the
share does not, `fill_changed` lays out again only the children in
`height_readers`. A height-only window change is that path.

### 8.2 The rule

`fill_aside` keeps the lane it filled, not only its total. In
`lane_answer`, an ask that writes, of a block lane whose share is not the
ask's, takes a lane kept for the container at the ask's share and gap in
place of the written one. `fill` then finds the share equal and the height
bases changed: it lays out again the children that read them, asks no
other, and writes every child from the lane's pending layouts, as after
`fill_all`. What the taken lane replaces is what `fill_all` replaces: the
tree, the handles, the pending layouts and the facts are new either way.

Asked as before: no lane kept, or kept at another share or gap; a size
query; a flex lane; a declined aside fill, which also drops a lane kept
before it, since it laid some children out at its own share; a lane with
a changed or inserted child (never answered aside). A flex lane is left out because an
item's layout takes the column's height as its available height and as
whether its own height is definite (`lane_flex_child.rs`), for every item
and not only the readers; that an item reading no height base is laid out
the same either way is not established.

The kept lane has slice 4's lifetime: a field of the layout's `BoxTree`.

### 8.3 Tests

Red before: `a_width_change_asks_each_row_once_and_lays_it_out_once`
((2, 2) for (1, 1)); the dashboard, 1 ask and 10 boxes laid out per order
row for 2 and 11; `a_block_lists_layout_at_the_querys_width_asks_no_row_again`;
the `resized_list` fixture's asks, 7 for 11.

Guards: a row that reads the height bases is asked once more than the
rest and matches a fresh update; a flex-column list is asked as before, in
a document and asked directly; a block list's layout at another width than
the query's asks every row, as does one after a query at another width
that declined part way. Chromium: `resized_readers`, a list as tall
as its column leaves, with rows of percentage minimum height and `top`, at four sizes with other heights, narrowest first, taken through
them and back.
