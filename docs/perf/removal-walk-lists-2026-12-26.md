# A removal walks its subtree in lists the arena keeps (2026-12-26)

`Document::remove` walks each removed subtree twice: `forget_subtree`
drops what the document keeps for each node, and `Arena::free_subtree`
frees the slots. On main before this change each walk made new lists,
three per removal. A keyed `{for}` removes each row with its own
`Document::remove` call, so a search that hides 3,000 rows made 9,000 lists.
The pull request that adds this file keeps two lists in the arena
(`arena_walk_list.rs`). A walk takes a list empty and puts it back
emptied. A list keeps room for at most 1,024 ids (8 KiB), so a large
removal gives back what it grew. Nodes are forgotten and freed in the
same order as before, and nothing is deferred.

This study is for people working on Vapors. Earlier work on the same
search is in [automatic-retention-2026-12-21.md](automatic-retention-2026-12-21.md)
and [bounded-text-cache-2026-12-24.md](bounded-text-cache-2026-12-24.md).

## Findings

- **Typing a letter that hides all 3,000 orders costs 15.9M fewer
  instructions (−5.9%), counting the edit, the next update and the
  drain of held nodes** (271.3M → 255.4M). All of it is in the edit.
  The next update and the drain change by less than 0.1M.
- **Typing a letter that hides 1,690 of 3,000 costs 8.2M fewer (−3.3%)**.
  The edit costs 9.1M fewer and the next update 0.9M more.
- **Hiding 750 interleaved rows with a status pill costs 1.8M fewer
  (−0.9%)**. The edit costs 3.9M fewer and the next update 2.0M more.
- The next update's rise on those two edits is not explained. It
  appeared in each of three runs of this change, each against a build
  without it: 0.5M to 1.0M on type n, 0.8M to 2.4M on the pill.
- Edits that remove nothing (clearing the search, sorting, showing the
  pill again) change by 0.8M or less in total.
- How much the measurement moves between a build of 0aef54a6 and a build
  carrying this change switched off, which remove the same way, was
  measured beforehand with the harness. It was up to 8.3M on
  the edit that re-adds 3,000 rows, 2.9M on type n's drain and at most
  0.2M on typing z. It was not measured separately for the pill.

## Method

The harness is a gui-bench-app test that is kept out of this repository.
It mounts the orders page at 3,000 rows and turns holding on, as
`ElementsApp` does (`Document::hold_freed`, `vapors_signals::hold_disposed`).
It then runs eight edits in order: type z, clear, type n, clear, sort on,
sort off, a status pill off, then on again. Each edit is measured in
three parts:

- the edit: the input handlers and their synchronous effects;
- the next `Document::update`;
- the drain: `reclaim` until nothing is held.

Callgrind counts each part separately, with collection toggled on one
`#[inline(never)]` wrapper. The binary is built with the judged profile
(release, one codegen unit). Base is 0aef54a6 and head is this pull
request's implementation commit, each with the harness and in its own
target directory. The test binaries differ: their SHA-256 hashes begin
6bd29d7d and 507c6306.

The run used one machine: an Intel Core i5-10500T, Linux 6.12, Rust
1.99.1 and Valgrind 3.24.0.

## Results (instructions, millions; base → head)

Totals and changes are computed from unrounded counts.

| edit | edit part | update | drain | total | change |
|---|---|---|---|---|---|
| type z (3,000 → 0 rows) | 76.5 → 60.6 | 164.1 → 164.1 | 30.7 → 30.7 | 271.3 → 255.4 | −15.9 |
| clear (0 → 3,000) | 167.7 → 167.6 | 941.2 → 941.4 | 0 | 1,108.9 → 1,109.0 | +0.0 |
| type n (3,000 → 1,310) | 48.1 → 39.0 | 181.9 → 182.7 | 17.5 → 17.5 | 247.5 → 239.3 | −8.2 |
| clear | 100.6 → 100.6 | 595.1 → 594.9 | 0 | 695.7 → 695.5 | −0.2 |
| sort on | 56.8 → 56.7 | 415.0 → 415.0 | 0 | 471.7 → 471.8 | +0.1 |
| sort off | 53.9 → 53.9 | 712.0 → 711.2 | 0 | 765.9 → 765.2 | −0.8 |
| pill off (3,000 → 2,250) | 27.9 → 24.0 | 179.3 → 181.3 | 8.1 → 8.1 | 215.3 → 213.5 | −1.8 |
| pill on | 51.0 → 50.8 | 351.8 → 351.8 | 0 | 402.8 → 402.6 | −0.2 |

In an earlier count of the same base, typing z's edit spent 8.4M in
`check::nodes`, 5.6M in `Vec` growth (15,000 calls) and 5.2M in
`extend`; head still pays part of the `extend`, into the kept lists.

## What was decided against

Collecting a whole keyed removal into one Document call emitted by the
compiler would also batch `mark_children_changed` (4.07M on typing z)
and some of `Document::remove`'s own instructions (6.0M in all). That
bound, 10.1M or 3.9% at most, was computed from head's Callgrind counts,
not measured. A doc-hidden helper for generated code would be needed.
The project lead decided that this gain does not justify the helper.

## Correctness

The keyed-removal tests (`keyed_removal_lifecycle.rs`,
`keyed_removal_storage.rs`) pass on main and on head. They cover:

- each removed row's cleanup runs once, inside the edit;
- removed rows' effects end, and kept rows' effects still run;
- focus and `:focus-within`: dropped when the focused row is removed,
  kept when other rows are removed;
- kept rows keep their nodes through a mixed edit;
- the held count;
- a remount takes the slots the removal freed;
- each edit's result equals a full build of the same tree.

`a_removal_after_the_first_makes_no_node_list_for_its_subtree` fails on
main. Two further tests pin what the lists keep after a large removal.

## Limits

- Instructions are not time, and no latency was measured for this change.
- Once an accessibility update has been taken (`ElementsApp` takes them
  while assistive technology is connected), `Document::note_freed` still
  lists each removed subtree's elements for the next take, one list per
  removal. The harness took no accessibility update, and this change
  leaves that list as it was.
- One page was measured, headless, on one machine.
- The harness is not in the repository, so the instruction counts cannot
  be repeated from it alone. The correctness tests can.

## How this was done

AI agents did the work. One agent wrote the change, the tests, the
harness and this study, and ran the measurements. A coordinating agent
and the project lead decided what was tried and what is claimed here. An
independent agent reviewed the pull request's diff. Nobody has repeated
these counts.
