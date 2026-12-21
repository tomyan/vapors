# Earlier performance work: an index (2026-12-21)

What was measured in Vapors before
[automatic-retention-2026-12-21.md](automatic-retention-2026-12-21.md),
what each record concluded, and whether a fresh checkout can repeat it.
Failed and inconclusive work is listed with the rest. Every record in
`docs/perf/` is listed; the pull requests are a selection. Each line
restates its record or pull request, read on 2026-12-21 at bef198ec. Two
records were replayed that day (below); no other was run again. Times from
different records were taken in different sittings and are not comparable.

A pull request is squashed when it merges, so the revision a record names
may differ from the merged commit. Where the table says "not on main", the
revision is reachable only by its id or its pull request.

## Counts from commands in this repository

These are instruction, box or byte counts. Two were replayed; see the
section after the table.

| record | question | result | revision |
|---|---|---|---|
| [splice-layout-2026-11-13](splice-layout-2026-11-13.md) | What do inserting and removing a row cost, by phase? | An insert costs about 630,000 instructions more than a remove, about 560,000 of it in style; both grow by the same amount per row. Editing the box children in place then took 1,446 instructions a row off layout. **Negative:** the accessibility ceilings failed on main | ed4e4704 with pull request 270's report |
| [insert-style-2026-11-13](insert-style-2026-11-13.md) | Why does style grow with rows on an insert? | A recheck of the whole tree, 45 instructions a row | adb3b677 |
| [class-add-paint-2026-11-13](class-add-paint-2026-11-13.md) | Why does paint grow when a class is added? | Two ordered lists moved every later entry on an insert | adb3b677 |
| [style-s1-2026-11-13](style-s1-2026-11-13.md), [style-declared-2026-11-13](style-declared-2026-11-13.md) | How much of restyling an element is copying values and checking undeclared properties? | A class edit's style phase fell 33%, from 600,000 to 403,000 instructions, and the second change took off another 3% of the original | on 00dbc38b and 7c4fc70d |
| [text-shaped-2026-11-12](text-shaped-2026-11-12.md) | Is each row's text shaped more than once? | Yes, at several widths. Shaping once took 18% off layout per row on a 10,000-row mount and added 2 KiB a row | on 00678dc |
| [scroll-frames-2026-11-14](scroll-frames-2026-11-14.md) | What grows with the number of scroll containers? | Five paint and batch costs, fixed. **Limit:** a body scroll's paint still grows with them | #283 to #316 |
| [iu4-scroll-frames-2026-11-12](iu4-scroll-frames-2026-11-12.md), [iu4-4c-2026-11-13](iu4-4c-2026-11-13.md), [iu4-pr5-2026-11-13](iu4-pr5-2026-11-13.md) | Can a scroll avoid repainting and rebuilding draw batches? | Paint, then drawing, became flat in rows. **Negative:** a scroll's drawing still does not equal an idle frame's, and the last change made insert updates 17% to 21% dearer | named there by pull request |
| [f3-baselines-2026-11-17](f3-baselines-2026-11-17.md) | How many draw batches do clips cause? | Counts kept as a baseline and pinned by a GPU test | e703e267 with #461's changes |
| [flex-lane-2026-11-14](flex-lane-2026-11-14.md) | What does an insert into a flex column cost in layout with the lane? | About 605 instructions a row. **Limit:** measured on a working tree, with no run without the lane beside it | on 5b30dab0, not on main |
| [memory-per-element-2026-11-14](memory-per-element-2026-11-14.md) | How does the retained heap scale with elements? | The slope reached 34,736 bytes an element at 16,384 rows, because each block of a list kept the whole list's capacity; two fixes brought it to 11,384. Requested bytes, not resident memory | before: 7c4fc70, which does not hold the tool; after: 35715900, not on main |
| [mount-2026-11-12](mount-2026-11-12.md), [mount-shared-2026-11-12](mount-shared-2026-11-12.md) | What does mounting a row cost, before and after sharing styles? | Work is linear in rows; the second record gives the change by phase | adc1973, 01a5807, not on main |
| [a11y-phase-2026-11-12](a11y-phase-2026-11-12.md) | What does the accessibility update cost? | Per-row figures and the ceilings set from them | several, named there |
| [first-frame-2026-11-16](first-frame-2026-11-16.md) | Where does a large page's first frame go, and do build-time styles shorten it? | Layout is about two thirds of it at 10,000 rows. **Negative:** styles compiled at build time bought no first-frame time and added 0.9% instructions | 160b9663 |
| [bookkeeping-2026-11-17](bookkeeping-2026-11-17.md) | Can that added cost be removed? | 27 M of the 30 M instructions were removed | e4be3ecd, not on main |
| [w6-positioned-2026-11-17](w6-positioned-2026-11-17.md) | What do positioned rows cost? | First numbers for a page whose paint order is not its tree order | a tree on 9547e1a4 |
| [microbench](microbench.md) | Can a small regression be caught before a timed run? | Yes by instructions: equal builds differ by at most 0.13%, and a planted 2.74% rise fails. **Negative:** wall times were withheld in all five runs, because other work could not be kept off the core's sibling | 0bfb2ae1, not on main |

### Two records replayed

Each was built in a fresh checkout and run three times on 2026-12-21, on an
Intel i5-10500T with Intel UHD 630 graphics. The outputs are not kept here.

| record | revision | result |
|---|---|---|
| memory-per-element, "With #327 and the layout boxes cut" | 35715900, a commit of pull request 333, in `refs/pull/333/head` | **Repeats exactly:** every cell, in all three runs |
| the same table | 3eec241f, pull request 333 as squashed on main | **Differs:** 12,887 bytes an element at 16,384 rows, 1,503 more than the table's 11,384. The branch had taken in later work from main before it was squashed |
| splice-layout, "Insert" | 9d8f579b, the commit of pull request 270 just before the one that added the table, in `refs/pull/270/head` | Update is within 0.04% of the table, paint within 0.01%, layout within 0.1% and style within 1%. Accessibility is 0.24% to 0.29% below it |
| the same table | 84d1498b, pull request 270 as squashed on main | Update is within 0.03%, paint within 0.01%, layout within 0.14% and style within 0.5%. Accessibility is 0.27% to 0.30% above it |

Both splice-layout replays exit 1, and that is the expected result: the
command fails when the accessibility phase is over its ceilings, which the
record says main was. Accessibility repeats within 0.03% in one build and
moves by about 0.27% from the table in each of these two, in opposite
directions. The cause is not known.

So a record is best replayed at the commit its table was measured on, which
GitHub keeps in the pull request's `refs/pull/<number>/head`. The squashed
commit can give other figures.

## Times on one machine

| record or pull request | result | can it be repeated? |
|---|---|---|
| [scene-run-f0](scene-run-f0-2026-11-14.md), [scene-run](scene-run-2026-11-13.md), [scene-run-r3a2](scene-run-r3a2-2026-11-17.md) | A scripted 60 s 3D run, each frame against a 16.7 ms budget | The command and raw output are in the repository. The first ran on main (06b0c94); the other two revisions are not on main |
| [one-scene-run](one-scene-run-2026-11-14.md) | The same for a page mixing HTML, CSS and 3D | Its revision, 7bcb59a, is on no branch. Frames run back to back, with no present |
| [baseline](baseline-2026-11-10.md) | The first timings of the rows and racer pages, reported and not judged | Revision 2b20ec1, not on main |
| [f7b-msaa](f7b-msaa-2026-11-17.md) | GPU time at 4 samples a pixel against 1: 0.25 to 1.3 ms a frame more | Its revision, dad11c98, is not on main. **Limit:** the phone measurement was still pending |
| [timed](timed-2026-11-12.md) | **Negative:** three of the plan's targets (draw, insert, scroll) did not hold on main | On main at 9b405f9 |

## Drawing quality

These two compare pixels, not cost, and are listed because they are kept
with the performance records.

| record | result |
|---|---|
| [s3b-antialiasing](s3b-antialiasing-2026-11-14.md) | Antialiasing methods against Chromium. **Negative:** the mesh method then in use failed most icons |
| [s4b-elliptical-corners](s4b-elliptical-corners-2026-11-15.md) | How many steps an elliptical corner's distance needs: four |

## Exploratory

The code of these is on main, or in a closed pull request, but the times
cannot be reproduced from public sources: the runner's changes, or the
build timed, are not public. The benchmark itself
([gui-bench](https://github.com/zortax/gui-bench)), its compositor
([fakeland](https://github.com/zortax/fakeland)) and the Vapors app
(`crates/gui-bench-app`) are. The figures are
the ones in the pull requests.

| pull request | what it tried | what it reports |
|---|---|---|
| [#660](https://github.com/tomyan/vapors/pull/660) | Splice one absolutely positioned box into paint order instead of walking the page | A menu's response at 3,000 rows: 91.0 to 28.8 ms, three rounds. The merged commit is later than the one timed |
| [#673](https://github.com/tomyan/vapors/pull/673) | Keep styles across a window resize | Elements restyled by a width change: 39,207 to 0. **Limit:** layout calls hardly moved (153,654 to 150,417); no frame time was measured |
| [#674](https://github.com/tomyan/vapors/pull/674), closed | Reuse an out-of-flow box's layout across a width change | **Rejected:** two reviews found documents it would lay out wrongly |
| [#675](https://github.com/tomyan/vapors/pull/675) | Answer a repeated size query from the first total | **Negative:** no clear change in resize time |
| [#691](https://github.com/tomyan/vapors/pull/691) | Draw only the changed regions into a kept image | Costs one image the size of the window and a copy on every drawn frame |
| [#716](https://github.com/tomyan/vapors/pull/716) | Build a component's root detached and place it once | Showing 750 of 3,000 rows: faster in both blocks (20.4 and 15.3 ms). Hiding them: mixed |
| [#717](https://github.com/tomyan/vapors/pull/717) | Skip shader work that cannot change a pixel | Hiding rows: faster (5.8 and 4.2 ms). **Inconclusive** for showing them. Builds that differ in nothing had differed by up to 6.0 ms there |
| [#718](https://github.com/tomyan/vapors/pull/718) | Seven cuts to the CPU work of removing and inserting keyed rows | Faster both ways, measured together, so no single cut has its own result |
| [#755](https://github.com/tomyan/vapors/pull/755) | Drop removed rows after the present | 8.6 M instructions leave the click that hides rows, and 8.9 M are done after the present |
| [#557](https://github.com/tomyan/vapors/pull/557), closed | Compare layout designs on the same trees | A spike, not merged |

The [one-tree plan](../plans/one-tree.md) is a design.

## What would make more of this repeatable

- The changes made to gui-bench's runner for these sessions, in public.
- Each measured revision on a public ref.
- The raw samples of the timed runs, with the scripts that judge them.
