# Flag holders: a pointer or focus flag change visits its chains, not the document

Status: in progress, 2026-12-04 (entry 222). Branch
`elements/e222-flag-holders` from main dd7f1eb4. Merge is held for the
lead.

## 1. What was measured

`Document::set_flag_only` (`crates/elements/src/events_tree.rs`) walks
every element of the document each time `:hover`, `:active`, `:focus`,
`:focus-visible` or `:focus-within` moves. It runs for a pointer move
that changes the hovered element, and for an update that changes the
element under a resting pointer (`rehover_in`), which is most frames
while a page scrolls under the pointer.

From gui-bench's 3000-row dashboard at Vapors 0f7829f6 (gui-bench
`results/flag-scan-2026-12-04/README.md`; the scan's code is the same at
dd7f1eb4): a scan takes about 4 ms; it is 76% of the main thread's
samples in the hover measurements, 50 to 56% in the scroll ones and 4 to
9% in the clicks. Hover's input to commit grows from 1.95 ms at 30 rows
to 5.73 ms at 3000.

This is CPU time before the commit. The 17.5 to 17.7 ms from commit to
ready is GPU time after it, the same at every row count, and this change
does not touch it.

## 2. The change

The document keeps, for each of the five flags, the elements that hold
it now (`FlagHolders`, private to `Document`, in `flag_holders.rs`). A
change clears the flag on the holders that are not in the new chain and
sets it on the new chain's elements, and the new chain becomes the
holders. Nothing else writes these five flags.

What stays as it is:

- **Which elements end with the flag.** The target and its ancestors
  for `:hover`, `:active` and `:focus-within`; the target alone for
  `:focus` and `:focus-visible`.
- **The marks.** Each element whose flag changed is marked as today
  (`note_change`, `mark_flag`), so the same elements restyle. They are
  marked in holder order and then chain order, not document order; the
  marks are a set.
- **A removed holder.** Its id is stale. It is skipped
  (`Arena::contains`), as the scan never reached it. Its ancestors keep
  the flag until the flag next moves, as today.
- **A holder put under another parent.** The ancestors it had keep the
  flag until the flag next moves, and then lose it, as today: they are
  still in the holders.
- **A target not under the root.** The scan set nothing on an element it
  did not reach. The new code sets a flag only on a chain that ends at
  the root.
- **Text nodes.** A chain's text node takes no flag.

The holders are at most one chain long per flag, and a removed holder
stays listed only until that flag next moves.

**One answer in two places.** The flag bits on the elements and the
holder lists must agree. In debug builds each change ends by scanning
the document and asserting that the elements under the root holding the
flag are the listed holders. That scan is the cost this change removes,
so it runs in debug builds only and is not counted as visits. It would
go if the flag bits were read from the holder lists alone.

## 3. Public surface

Nothing public is added or changed. The visit count is a private field
of `FlagHolders`, and the tests that bound it are a unit-test module of
the crate (`src/flag_holders_tests.rs`), which can read it.

## 4. Slices

| # | Slice | Accepted when | Status |
|---|---|---|---|
| F1 | The count, on the scan as it is, and the tests | The count tests fail on the scan: visits at 1,000 rows are not those at 10. The semantics tests pass | written, not run |
| F2 | The holders | The count tests pass: a hover move, a scroll under the pointer, a click, a focus move and a pointer leaving visit the same number of elements at 10 and at 1,000 rows, 40 at most. Every existing pointer, focus and capture test passes. Each new check is seen failing with what it guards broken | written, not run |
| F3 | Timing before and after | gui-bench's hover and menu phases at 3000 rows (`results/entry-143/measure.sh`, as entry 214's A/B), main against this branch, three rounds; and a scroll phase if the lead wants one | not started |

## 5. Tests

`crates/elements/src/flag_holders_tests.rs` (counts, inside the crate)
and `tests/flag_holders.rs` (a holder removed or moved before the flag
next moves, through the public API). The existing `pointer_states`, `pointer_capture*`,
`rehover_changed`, `focus*` and `touch_pointers*` tests hold the rest of
the semantics.

## 6. Noticed, not changed

- After a hovered element moves to another parent and stays under the
  pointer, the update's hit test finds the same element, so no flag
  moves: the parent it had keeps `:hover` and the one it has does not
  get it, until the pointer next changes element. This is main's
  behaviour and this change keeps it.
- `vapors-perf`'s scaling judge has no workload that moves the hover
  between rows. One would hold this bound in release builds.
- `next_in_tab_order` (`focus.rs`) also walks every element, once a Tab.

## 7. Evidence

Nothing has been built or run yet: the machine is in use, and builds
wait for the lead's slot.
