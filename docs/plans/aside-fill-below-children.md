# What a size query answered aside leaves below a lane's children

Evidence, the designs tried and their reviews:
`~/projects/gui-bench/results/entry-252-aside-below/` (`README.md`,
`repair-design.md`, the failing tests and four git bundles of the
investigation branches).

## 1. The defect

A size query of a lane container whose lane is written and unchanged, at
another share or other height bases, is answered aside: a new lane is
filled over every child (`layout/lane_aside.rs`). Each child is asked for
a layout, so everything below it is left as for the query. When the
container's next layout is at the written inputs it asks no child again,
and what is below the children stays as the query left it.

It is on main, and was before #675: one row removed from a list whose
rows read the list's height gives a wrong layout
(`tests/lane_edit_readers.rs`). The list's box is built again with its
lane kept; what its parent asked it is asked again, its height first,
with no height base; the rows are laid out without one; and the layout
that follows finds the lane unchanged.

## 2. Slice 1 (action 80): the height bases only, block lanes

When `lane_answer` answers a block lane's size query aside at the written
lane's share (`Lane::heights_unknown_after_aside_at`), the written lane's
`heights`, the height bases its leaves
were made with, is set to unknown, whatever the aside fill returns. The
next fill of that lane then lays out again the children in
`height_readers` and no other, by `fill_changed`, as it does whenever a
lane's height bases change.

A child that reads no height base is the same under other height bases,
with everything below it: its two asks differ in `parent_size.height`
only, which a box reads for its own percentage height, minimum and
maximum. This is the equivalence #676 rests on, for block lanes
(`LaneKind::LAYOUT_TAKES_ASIDE`). A flex lane asks every item with whether
the column's height is definite, so it is left out.

Unknown, not the query's bases: a later fill at the query's bases would
then skip the readers, whose layouts for those bases were in the lane made
aside and are gone.

It adds asks of the readers to one later fill of the lane and removes
none. That fill may be in a later update, when the container's layout is
served from its cache in this one.

Counts: `tests/lane_edit_readers.rs` (a row removed, hidden; rows that
read the height and rows that do not) and
`layout/lane_aside_readers_tests.rs`.

## 3. Open, each tracked and none fixed by slice 1

The bundles named below are outside this repository, in the directory
above; nothing in the tree reproduces those rows.

| path | test | what it needs |
|---|---|---|
| height bases only, block lane, next layout served from the container's cache | bundle `e252-on-7898b3f7`, the second test | the layout made to reach the lane; no document known |
| height bases only, flex lane | none | whether an item that reads no height base is the same without a definite column height: it is not, by reading |
| another share, next layout at the written inputs | bundle `e252-on-7898b3f7`, the first test | every child laid out again: the cost on the known paths measured first |
| another share, rows with lanes of their own | bundle `e262-aside-reproducers`, two tests | as above |
| a query that declines part way, the rows after the decline included | bundle `e262-aside-reproducers`, the third test | as above |
| a size query that fills a lane which is not written | none; by reading | the layout made to reach the lane |
| a height-dependent decline with a reader row that has a lane of its own | none; a hypothesis | as the first row, one level down |
| a flex column filled in place by a size query, then laid out | none; a hypothesis | exists apart from aside fills |
| a row removed asks every other row (40 for 39 rows) | `tests/lane_edit_readers.rs`, pinned | a cost, not a wrong layout |
| a row hidden asks every other row twice (79) | the same | a cost: the list is built whole and every stale row is asked at each fill |
| layouts made under a size query outside lanes (Taffy's flex row with baseline-aligned items) | none; a hypothesis | not examined |

No repair that lays every child out again is proposed until its cost on
the known paths is measured.
