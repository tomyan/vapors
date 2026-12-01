# Splice D, narrowed: a stacked box put in or taken out on its own

Status: plan, 2026-12-01 (entry 214). This is the design note that
`splice.md`'s PR stack asks for before "D stacked splice" is built. It covers
only the cases measured in entry 143: an absolutely positioned box with a
positive `z-index` put in or taken out on its own, as gui-bench's Export menu
does. Every other stacked insert or removal declines and walks the tree, as
today.

## 1. What was measured

The figures are from entry 143 at main a862903c, on fakeland and the Intel
UHD 630, with 3000 rows (gui-bench `results/entry-143-menu/README.md`):
- **The update:** a click that opens or closes the Export menu takes a
  median 69.7 ms from input to commit; the click's press takes 5.5 ms.
- **The decline:** opening declines the splice with `InsertedStacked`, and
  closing with `FreedStacked`. Each then walks paint order over 39,211
  elements.
- **The cost of the walk:** 42 of the 75.5 ms sampled per click are the
  walk. About 24 ms more come from what a walk makes afresh rather than
  patching: hits, maps, extents, the paint read and the drawing steps.

## 2. The case

The menu is `{if open}<div class="menu">…</div>{/if}`:
- **The menu:** `.menu { position: absolute; z-index: 1 }`;
- **its children:** plain `div`s;
- **its parent:** `.export-anchor`, absolutely positioned with `z-index:
  auto`, which is the menu's containing block;
- **above that:** a relative `.topbar` and in-flow boxes up to the root,
  none of them a stacking context and none scrolling;
- **the only `z-index` on the page** is the menu's.

## 3. Paint order of such a box

From `paint_order.rs`:
- A box R with `position` not static and `z-index` set, not fixed, roots a
  stacking context.
- **Its steps:** when every box below R has the default stacking (not
  positioned, no `z-index`, not scrolling) and R does not scroll, R's steps
  are one contiguous run: `Box(R)`, the `Box` steps of its descendants in
  tree order, `Outline(R)`, then their `Outline` steps. Nothing outside the
  run belongs to R's context, and no step of R's lies elsewhere.
- **Its place:** R is one of its enclosing context's layers, which are
  painted after that context's in-flow content and outlines, sorted by
  `z-index`, with ties in tree order.
- **Thumbs:**
  - a scroll container's thumb moves after its positioned descendants that
    an enclosing context paints later (`thumb_order.rs`);
  - with no scroll container between R and the root, no thumb moves for R;
  - with the root not scrolling, there is no root thumb after the layers.

## 4. The conditions, read at the update

### Insert

A run of exactly one new slot R under the reshaped owner O is spliced, not
walked, when all of these hold:
1. R's stacking is "a top context": absolutely positioned (out of flow,
   not fixed), `z-index` > 0, not scrolling (`Stacking::top_context`). A
   relatively positioned box with a `z-index`, as W6's rows are
   (`docs/perf/w6-positioned-2026-11-17.md`), is left out, so its pinned
   declines stay.
2. Every box below R has the default stacking, and none has a place in the
   kept order (the checks `in_flow_subtrees` already makes for a plain run).
3. R is hoisted by O (`LayoutBox::hoisted`): O is R's containing block.
   - The clip tree then puts R under O, as it does a plain box.
   - The scroll chains then join R to O's chain, as they do a plain box.
4. From O up to the root, each box is its parent's child, and none roots a
   stacking context or scrolls. Each step reads `Placement::up`, and the
   up slot's children are checked to hold the box, because `up` names the
   containing block of an out-of-flow box.
   - R's enclosing context is therefore the root.
   - No thumb moves for R.
   - Cost: each step reads the parent's child list, so a path through a
     long list pays that list's length, for example a menu inside a row.
     The menu's path runs through the top bar and the page's shell, a few
     children each. A kept parent index would make it O(depth); that is
     left until a workload shows the term.
   - The root is on the path too. It never scrolls (vapors refuses
     viewport scrolling, `html` or `body` with `overflow: scroll`), so no
     root thumb follows the layers.
5. R's `z-index` is greater than that of every other layer of the root
   context. This is read from a kept list (section 5).

**Then:** R's run goes at the end of the kept steps, in one edit, after
every other edit at that place. A plain run's outlines can also go at the
end, when the owner's layer closes the order, and the root context paints
its flow and z-index 0 layers before its positive layers. The new
slots are added under their parents: R under O, and each box below R under
its parent.

### Removal

The freed slots are spliced out by place, as plain rows are now, when all of
these hold:
1. Every freed slot that held a stacking other than the default held a top
   context, as in insert condition 1.
2. No freed slot held a positioned box of any other kind, nor a scroll
   container. A freed `Box`, `Outline` and nothing else is what
   `removals()` takes out.
3. The owner's path to the root meets insert condition 4. The condition is
   needed here because of thumbs: no kept thumb was moved after a freed
   step.

### Declines

Every other case declines with the reason it gives today:
- **inserted:** `InsertedStacked`;
- **freed:** `FreedStacked`;
- **otherwise:** `Restacked`, `NotOneOwner` and the rest.

No new reason is added, so `SpliceDecline` and `UpdateCounts` are unchanged,
and so is every test that names a decline.

## 5. The kept list of top layers

`KeptOrder` gains `top: Vec<(usize, i32)>`:
- **What it holds:** the root context's layers with `z-index` > 0, as slot
  and `z-index`, in paint order.
- **On a walk:** the walk fills it from the sorted layers it already makes
  in `Walk::context(0)`, at no extra pass.
- **On a plain splice:** it is unchanged. A plain splice inserts and frees
  only default boxes, and a changed stacking on a kept box declines
  (`Restacked`).
- **On a stacked insert:** R is pushed at the end.
- **On a removal:** the freed slots are taken out.

The debug check (`kept_order_check.rs`) compares it with a fresh walk's, as
it does the steps, the clip tree, the clips and the chains. Condition 5 then
reads its last entry: O(1) per update.

**Alternative considered:** scan the stackings for `z-index` > 0 at each
stacked insert. That costs O(slots) and nothing kept, but it puts a per-row
term back into a change that splice.md wants judged flat (`--scaling
PositionedStackedInsert` as `Insert`).

## 6. What stays as it is

- **The walk:** a declined update walks as today. It also fills `top`
  (section 5), which is the one change to it.
- **The debug checks:** every spliced update is still compared with a fresh
  walk (`kept_order_check.rs`) and with fresh paint (`kept_paint_check.rs`).
  The tests also compare the result with a full update through the oracle.
- **Public API:** no change. No public type gains or loses anything, and no
  page draws or hits differently.
- **The one-tree migration:** D1 to D3 do not touch the files changed here.
  Scene anchors are `display: none`, so they have no box and no steps.
  A later scene context in paint order (M-c) would not meet conditions 1
  and 2, so it would walk.

## 7. Slices

| # | Slice | Accepted when |
|---|---|---|
| D-n0 | This note, with the tests. The accepted cases are red; the fallback cases are pinned green | The insert and removal of a menu-like box on a rows page fail on `order_walks` 1. Each fallback case asserts its decline and matches a full update |
| D-n1 | Removal: a top context's subtree taken out by place | The removal case is spliced: `order_walks` 0, `order_splices` 1, matching a full update. The removal fallbacks still decline. Each new condition is proven by breaking it |
| D-n2 | Insert: a top context appended, with the kept `top` | The insert case is spliced, and `top` matches the fresh walk's in the debug check. The insert fallbacks still decline. Each condition is proven by breaking it |
| D-n3 | gui-bench's menu | A bench app test pins open and close as spliced. The counts are recorded at 3000 rows |
| D-n4 | Timing | Entry 143's menu measurement is repeated on the same machine, fakeland and settings, against a862903c |

**Fallback cases**, each declining with today's reason:
- the box with `z-index` 0, with `z-index: auto`, with negative `z-index`;
- the box relatively positioned, fixed, or scrolling;
- a positioned box below it;
- its containing block not its parent;
- a scroll container on the path;
- a stacking context on the path;
- an equal or higher `z-index` elsewhere in the root context.

D-n0 to D-n3 are one pull request, a commit each. D-n4 is recorded in
gui-bench's results and in the pull request.
