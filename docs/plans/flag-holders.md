# Flag holders: a pointer or focus flag change visits its chains, not the document

Status: built, 2026-12-05 (entry 222). Branch
`elements/e222-flag-holders`, begun on main dd7f1eb4 and rebased onto
0137007b; pull request #672. Merge is held for the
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

One thing differs from main, on purpose, and matches Chromium:

- **A holder moved out from under the root and still alive** (put under
  a parent that is placed nowhere). Main's scan did not reach it, so it
  kept the flag while the flag moved on, and came back with it if it was
  placed under the root again before that flag's next change. Here it is
  a listed holder and loses the flag at the flag's next move, in the
  document or out of it. Tom's condition (2026-12-05) was that this
  match Chromium, and it does: section 2a. Matching main instead would
  mean listing such holders apart until they return or are removed.

## 2a. Chromium on an element that leaves and returns

`node scripts/chromium-detached-flags.mjs`, Chromium 157.0.8103.0,
2026-12-05, exit 0. `#a` in `#p1` holds the flag, is appended to a
`<div>` in no document, and is appended to `#p1` again, with the flag
moving on (the pointer moves or comes up, `#b` takes focus) either while
it is out or after it is back. Six cases, flags read at each step and
two frames later.

**What this change is held to** (`src/flag_detached_tests.rs`): in the
three cases where the flag moves while `#a` is out, `#a` and `#p1` hold
no such flag once `#a` is back (`#a put back: a[-] p1[-]`), for
`:hover`, `:active` and `:focus` with `:focus-within`. Main gives `#a`
the flag back in each.

**Where Vapors and Chromium differ, on main and on this branch alike.**
None is changed here; each is about the moment the element leaves, which
this change does not touch:

1. Chromium takes every flag off `#a` and off `#p1` in the same task as
   the move out (`#a moved out: a[-] p1[-]`). Vapors leaves them until
   that flag next moves. For `:hover` the next update's hit test moves
   it, one update later. For `:active` it stays on `#p1` until the
   button comes up.
2. Chromium ends focus when the focused element leaves
   (`active=BODY`), and putting it back does not return focus. Vapors
   does so for a removed element (`drop_focus_within`) and not for one
   moved under a parent that is placed nowhere: `active_element` still
   answers it, and `#p1` and `body` keep `:focus-within` until focus
   next moves.
3. While the button is down and `#a` is out, Chromium shows `:active`
   on what is now under the pointer (`p2[hover active] b[hover active]`
   two frames on). Vapors has no such transfer.
4. With `#a` put back before the flag moves: Chromium's `#a` has lost
   `:active` and `:focus` for good, and takes `:hover` again two frames
   on because the pointer is over it. Vapors' `#a` still holds all
   three, never having lost them (1 and 2).

Closing 1, 2 and 4 would be one change: what `remove` does for focus,
done for all five flags and for a move out from under the root as well.
It is not part of this entry; the lead has raised it as entry 229.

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
| F1 | The count, on the scan as it is, and the tests | The count tests fail on the scan: visits at 1,000 rows are not those at 10. The semantics tests pass | done, see Evidence |
| F2 | The holders | The count tests pass: a hover move, a scroll under the pointer, a click, a focus move and a pointer leaving visit the same number of elements at 10 and at 1,000 rows, 40 at most. Every existing pointer, focus and capture test passes. Each new check is seen failing with what it guards broken | done, see Evidence |
| F3 | Timing before and after | gui-bench's hover and menu phases at 3000 rows (`results/entry-143/measure.sh`, as entry 214's A/B), main against this branch, three rounds, with a scroll phase | done, see Evidence |

## 5. Tests

`crates/elements/src/flag_holders_tests.rs` (counts, inside the crate),
`src/flag_detached_tests.rs` (section 2a's cases, held to Chromium) and `tests/flag_holders.rs` (a holder removed or moved before the flag
next moves, through the public API). The existing `pointer_states`, `pointer_capture*`,
`rehover_changed`, `focus*` and `touch_pointers*` tests hold the rest of
the semantics.

## 6. Noticed, not changed

- Where Vapors and Chromium differ when a holder leaves the document:
  section 2a.
- After a hovered element moves to another parent and stays under the
  pointer, the update's hit test finds the same element, so no flag
  moves: the parent it had keeps `:hover` and the one it has does not
  get it, until the pointer next changes element. This is main's
  behaviour and this change keeps it.
- `vapors-perf`'s scaling judge has no workload that moves the hover
  between rows. One would hold this bound in release builds.
- `next_in_tab_order` (`focus.rs`) also walks every element, once a Tab.

## 7. Evidence

2026-12-04, debug build, `VAPORS_TEST_TIER=unit cargo nextest run -p
vapors-elements`, on dd7f1eb4 plus this branch.

- **Red, at the F1 commit** (the count on the scan as it is): the five
  count tests failed, 7 others passed, exit 100. Visits at 10 rows
  against 1,000: hover move, scroll under the pointer and pointer
  leaving 13 against 1,003 each; a click 104 against 8,024; a focus move
  156 against 12,036 (26 against 2,006 where the action moved two
  flags).
- **Before that**, two faults in the new tests themselves: an empty
  array whose type could not be inferred (a compile error), and a page
  of two `<input>`s that layout refused (not flex items, no width). Both
  fixed in the F1 commit.
- **Green, at F2:** the 12 flag tests pass. The whole tier: 2,007 of
  2,007, 22 s, exit 0, with the debug scan assertion running on every
  flag change of every pointer and focus test.
- **Broken once each** and restored with `git checkout` and `touch`,
  the whole tier each time, exit 100 each:

  | Broken | Tests that failed |
  |---|---|
  | A stale holder not skipped | 26: the three removed-holder tests here, and `focus_review`, `listener_removal*` and `incremental_random` tests |
  | Holders outside the new chain not cleared | 288, the five count tests among them; the debug scan assertion fires |
  | The new chain not listed | 288, the same |
  | `set_flag_on` takes a target not under the root | `an_element_not_under_the_root_takes_no_flag_alone` |
  | `set_flag_chain` takes a chain not under the root | `a_chain_not_under_the_root_takes_no_flag` |
  | A text node kept among the takers | `a_text_node_gives_its_ancestors_the_flag_and_takes_none` |

  The last three passed every test at first: nothing reached those
  guards. The three unit tests named were added for them and each then
  failed on its break.
- **Restored:** 2,010 of 2,010, 21 s, exit 0. `cargo clippy -p
  vapors-elements --all-targets -- -D warnings` exit 0; `cargo fmt
  --check` exit 0.
- **The debug scan's cost:** the count tests at 1,000 rows take 0.07 to
  0.12 s each in a debug build.
- **`cargo xtask ci`** at 4f1b2fb4, on dd7f1eb4 before the rebase: 16 of
  16 steps, exit 0, 668 s (unit 521 s, gpu 30 s).

### After the review, on main 0137007b

2026-12-05. The independent review read 2e65bfff (the head then) and
found nothing blocking; its two findings and four of its five notes are
taken (one check of "under the root", `set_flag_only` private, the
panic's reproducing command, two more tests, this plan's status), and
the branch was rebased onto main 0137007b.

- The whole tier: 2,014 of 2,014, 21 s, exit 0; clippy and fmt exit 0.
- Broken once each and restored, the whole tier each time, exit 100:

  | Broken | Tests that failed |
  |---|---|
  | A holder out from under the root keeps its flag, as on main | the three of `flag_detached_tests.rs` |
  | Every element visited again | 9: the six count tests that compare two sizes, the new one among them, and the three guard tests, which count too |
  | `set_flag_on` takes a target not under the root (now through `attached`) | `an_element_not_under_the_root_takes_no_flag_alone` |
  | `set_flag_chain` takes a chain not under the root | `a_chain_not_under_the_root_takes_no_flag` |

- `cargo xtask ci` at 0dd15336, the head pushed as #672: 16 of 16
  steps, exit 0, 304 s (unit 224 s, gpu 31 s).
- The independent review's second read, of 0dd15336: nothing blocking.
  Taken from it: the Chromium script gives each protocol call a
  deadline, fails what waits when the socket closes, and exits 1 when
  `#a` or `#p1` shows the flag once `#a` is back in the three cases the
  tests cite. Seen failing: with the check pointed at the case where
  Chromium does hover `#a` again, exit 1 naming the line; with the
  deadline at 1 ms, exit 1 naming the call.
- The timing below was taken at 4f1b2fb4 on dd7f1eb4, before the
  review's changes and the rebase; neither changes what a flag move
  visits, and it was not taken again.

### F3: timing

2026-12-05, gui-bench `results/entry-222-ab/README.md`: main dd7f1eb4
against 4f1b2fb4, release builds, 3000 rows, fakeland at 1280x800@144,
three rounds in a quiet slot, all nine runs valid. Pooled medians:

| | main | branch | zgui |
|---|---|---|---|
| hover, input to commit | 6.45 ms | 2.37 ms | 3.58 ms |
| hover, response | 29.03 ms | 24.57 ms | 11.05 ms |
| menu click, input to commit | 5.63 ms | 1.90 ms | 4.12 ms |
| menu click, response | 28.23 ms | 23.98 ms | 9.78 ms |
| commit to ready (hover) | 17.66 ms | 17.78 ms | 2.90 ms |
| scroll, fps: median, lowest glide | 137.0, 100.0 | 141.0, 138.0 | 128.1, 125.0 |

- Every round agrees: hover's input to commit is 6.35 to 6.52 ms on
  main and 2.34 to 2.39 ms on the branch.
- `set_flag_only` is 50 to 51% of the main thread's samples while
  scrolling on main and under 1% on the branch; in the menu phase 77 to
  79% and 1 to 5%.
- Scroll's caveat: main's median here is 137 fps, not the runner's 98,
  because fakeland's `ctl scroll` sends 120 axis events a second where
  the runner sends 4 per refresh. So this shows the slow glides going
  away, not a 98 to 141 gain; the runner's own scroll cell was not rerun.
- Commit to ready is unchanged, as expected.
