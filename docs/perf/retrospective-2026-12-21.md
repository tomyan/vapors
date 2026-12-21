# Earlier performance work: an index (2026-12-21)

What was measured in Vapors before
[automatic-retention-2026-12-21.md](automatic-retention-2026-12-21.md),
what each record concluded, and whether a fresh checkout can repeat it.
Failed and inconclusive work is listed with the rest. Nothing here was run
again for this index: each line restates its record or pull request, read
on 2026-12-21 at bef198ec. Times from different records were taken in
different sittings and are not comparable.

A pull request is squashed when it merges, so the revision a record names
may differ from the merged commit. Where the table says "not on main", the
revision is reachable only by its id or its pull request.

## Counts a checkout can repeat

These are instruction, box or byte counts from commands in this repository.

| record | question | result | revision |
|---|---|---|---|
| [splice-layout-2026-11-13](splice-layout-2026-11-13.md) | What do inserting and removing a row cost, by phase? | An insert costs about 630,000 instructions more than a remove, about 560,000 of it in style; both grow by the same amount per row. Editing the box children in place then took 1,446 instructions a row off layout. **Negative:** the accessibility ceilings failed on main | ed4e4704 |
| [insert-style-2026-11-13](insert-style-2026-11-13.md) | Why does style grow with rows on an insert? | A recheck of the whole tree, 45 instructions a row | adb3b677 |
| [class-add-paint-2026-11-13](class-add-paint-2026-11-13.md) | Why does paint grow when a class is added? | Two ordered lists moved every later entry on an insert | adb3b677 |
| [flex-lane-2026-11-14](flex-lane-2026-11-14.md) | What does an insert into a flex column cost in layout with the lane? | About 605 instructions a row. **Limit:** measured on a working tree, with no run without the lane beside it | on 5b30dab0, not on main |
| [memory-per-element-2026-11-14](memory-per-element-2026-11-14.md) | How does the retained heap scale with elements? | The slope reached 34,736 bytes an element at 16,384 rows, because each block of a list kept the whole list's capacity; two fixes brought it to 11,384. Requested bytes, not resident memory | 7c4fc70 |
| [mount-2026-11-12](mount-2026-11-12.md), [mount-shared-2026-11-12](mount-shared-2026-11-12.md) | What does mounting a row cost, before and after sharing styles? | Work is linear in rows; the second record gives the change by phase | adc1973, 01a5807, not on main |
| [a11y-phase-2026-11-12](a11y-phase-2026-11-12.md) | What does the accessibility update cost? | Per-row figures and the ceilings set from them | several, named there |
| [first-frame-2026-11-16](first-frame-2026-11-16.md) | Where does a large page's first frame go, and do build-time styles shorten it? | Layout is about two thirds of it at 10,000 rows. **Negative:** styles compiled at build time bought no first-frame time and added 0.9% instructions | 160b9663 |
| [bookkeeping-2026-11-17](bookkeeping-2026-11-17.md) | Can that added cost be removed? | 27 M of the 30 M instructions were removed | e4be3ecd, not on main |
| [w6-positioned-2026-11-17](w6-positioned-2026-11-17.md) | What do positioned rows cost? | First numbers for a page whose paint order is not its tree order | a tree on 9547e1a4 |
| [microbench](microbench.md) | Can a small regression be caught before a timed run? | Yes by instructions: equal builds differ by at most 0.13%, and a planted 2.74% rise fails. **Negative:** wall times were withheld in all five runs, because other work could not be kept off the core's sibling | 0bfb2ae1 |

## Times on one machine

| record or pull request | result | can it be repeated? |
|---|---|---|
| [scene-run-f0](scene-run-f0-2026-11-14.md), [scene-run](scene-run-2026-11-13.md), [scene-run-r3a2](scene-run-r3a2-2026-11-17.md) | A scripted 60 s 3D run, each frame against a 16.7 ms budget | The command and raw output are in the repository. The first ran on main (06b0c94); the other two revisions are not on main |
| [one-scene-run](one-scene-run-2026-11-14.md) | The same for a page mixing HTML, CSS and 3D | Its revision, 7bcb59a, is on no branch. Frames run back to back, with no present |
| [timed](timed-2026-11-12.md) | **Negative:** three of the plan's targets (draw, insert, scroll) did not hold on main | On main at 9b405f9 |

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
