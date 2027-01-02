//! Whether a shape change can be spliced into the kept paint order, and
//! the splice (`docs/plans/splice.md`, section (c)), decided on each
//! update from what `ChangedSlots` holds and each box's `Stacking`,
//! never guessed. When each reshaped slot's children are its kept
//! children with runs of new slots inserted and runs of freed slots
//! removed, and no rebuilt box's stacking changed: each inserted run's
//! in-flow boxes (default stacking: in flow, no z-index, not scrolling)
//! go into their parent's flow run, before the next kept in-flow
//! sibling's or after the last in-flow box of the previous one, with
//! their outline steps in the enclosing frame's at the matching place;
//! its boxes positioned with `z-index: auto` go before the next kept
//! layer sibling's steps (`order_splice_layers.rs`), or after the layer
//! before them within their parent (`order_splice_previous.rs`); a top
//! context goes last (`order_splice_top.rs`); and the freed slots' steps
//! are taken out. A kept thumb that lies in the run a layer follows, or
//! right after a freed step, is put back where a walk puts it, after the
//! last box inside its scroller (`kept_order_thumbs.rs`). Anything else is
//! declined, and the whole tree is walked
//! (`kept_order.rs`), which is the exact answer. A debug build compares
//! every spliced order with one walked afresh (`kept_order_check.rs`).

use crate::changed_slots::ChangedSlots;
use crate::layout::LayoutBox;
use crate::paint_order::{Stacking, Stackings, Step};
use crate::slot_list::SlotList;
use crate::splice_decline::SpliceDecline;

/// Where a step is in the kept order, before the splice.
pub(crate) type Place<'a> = &'a dyn Fn(Step) -> Option<usize>;

/// One edit of the kept steps: `removed` steps taken out at `at`, a
/// place in the order before any edit, and `inserted` put in there.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Edit {
    pub(crate) at: usize,
    pub(crate) removed: usize,
    pub(crate) inserted: Vec<Step>,
}

/// A shape change as a splice: the edits of the steps, the new slots
/// each with its clip parent, parents first, and the top context put
/// in, if one was, with its z-index (`order_splice_top.rs`).
#[derive(Debug, Default)]
pub(crate) struct Splice {
    pub(crate) edits: Vec<Edit>,
    pub(crate) added: Vec<(usize, usize)>,
    pub(crate) top: Option<(usize, i32)>,
    /// The scroll containers whose kept thumb the splice puts back where a
    /// walk puts it (`kept_order_thumbs.rs`), each with the decline a walk
    /// counts when that place is not known.
    pub(crate) thumbs: Noted,
}

/// What the plan reads besides the boxes: each slot's placement
/// container (`Placement::up`), and of the kept order its top layers
/// (`KeptOrder::top`) and its steps.
pub(crate) struct Kept<'a> {
    pub(crate) up: &'a SlotList<usize>,
    pub(crate) top: &'a [(usize, i32)],
    pub(crate) order: &'a [Step],
    /// The scroll containers with a thumb step in `order`: carried over
    /// by every splice, which moves thumb steps but adds and takes out
    /// none (a box put in that scrolls, or a scroller freed, declines); the debug build
    /// holds them to the clips' scrollers (`frames_check.rs`).
    pub(crate) thumbs: &'a [usize],
    /// The labels of `order`, strictly increasing, and each kept step's label: what `removals` finds
    /// places from, in one pass.
    pub(crate) labels: &'a [crate::paint_labels::Label],
    pub(crate) label_of: crate::kept_order::LabelOf<'a>,
}

/// The change cannot be spliced, for this reason: the whole tree is
/// walked.
pub(crate) type Declined = SpliceDecline;

/// Scroll containers whose kept thumb the splice puts back, each with
/// the decline counted when its place is not known.
pub(crate) type Noted = Vec<(usize, Declined)>;

/// The splice of the `changed` slots of `boxes`, or `Declined`.
pub(crate) fn plan(
    (boxes, kept): (&[LayoutBox], &Kept<'_>),
    stackings: &Stackings,
    changed: &ChangedSlots,
    place: Place<'_>,
) -> Result<Splice, Declined> {
    let owners = owners::owners((boxes, kept), stackings, changed)?;
    let mut splice = Splice::default();
    let mut top_edit = None;
    let mut places = owners::Places::default();
    let put_in = owners::new_slots(boxes, owners);
    for reshaped in owners {
        let children = Children::of(&boxes[reshaped.slot].children, reshaped, &put_in);
        let made = (&mut splice, &mut top_edit);
        let edits = owner_edits((boxes, kept), stackings, (changed, &children), place, made)?;
        places.claim(reshaped.slot, &edits)?;
        splice.edits.extend(edits);
    }
    splice
        .thumbs
        .extend(layers::freed_thumbs(changed, kept.order, place));
    splice.edits.extend(removals(changed, kept));
    // last: a plain run's outlines can also go at the end of the steps,
    // where the owner's layer closes the order, and they paint before
    // the root context's layers; `spliced_steps` sorts stably
    splice.edits.extend(top_edit);
    Ok(splice)
}

/// The edits of one reshaped slot's inserted runs: each in-flow part's
/// box and outline edits, then each layer part's edit
/// (`order_splice_layers.rs`), so at a place both reach, the owner's
/// outlines, which close its frame, come before a layer after it. A top
/// context goes in `top_edit`, and every new slot in `splice.added`.
fn owner_edits(
    (boxes, kept): (&[LayoutBox], &Kept<'_>),
    stackings: &Stackings,
    (changed, children): (&ChangedSlots, &Children<'_>),
    place: Place<'_>,
    (splice, top_edit): (&mut Splice, &mut Option<Edit>),
) -> Result<Vec<Edit>, Declined> {
    let (mut flow, mut layered) = (Vec::new(), Vec::new());
    for run in children.inserted_runs(boxes)? {
        let alone = (children.owner, &children.new[run.clone()]);
        if let Some(put) = top::put_in(boxes, stackings, alone, (kept, &changed.freed), place)? {
            if top_edit.is_some() {
                return Err(Declined::InsertedStacked);
            }
            *top_edit = Some(put.edit);
            splice.added.extend(put.added);
            splice.top = Some(put.layer);
            continue;
        }
        for (part, positioned) in layers::parts(stackings, children.new, run) {
            let Splice { added, thumbs, .. } = &mut *splice;
            if positioned {
                let order = (kept, place);
                layered.push(layers::put_in(
                    (boxes, stackings),
                    children,
                    part,
                    order,
                    (added, thumbs),
                )?);
            } else {
                flow.extend(children.flow_edits(boxes, stackings, part, place, added)?);
            }
        }
    }
    flow.extend(layered);
    Ok(flow)
}

/// The freed slots' box and outline steps taken out (after every decline
/// check, as `placed` panics on a step with no place): one edit per run
/// of consecutive places.
fn removals(changed: &ChangedSlots, kept: &Kept<'_>) -> Vec<Edit> {
    let steps = |&(slot, _): &(usize, _)| [Step::Box(slot), Step::Outline(slot)];
    let mut wanted: Vec<crate::paint_labels::Label> = changed
        .freed
        .iter()
        .flat_map(steps)
        .map(|step| labelled(kept, step))
        .collect();
    wanted.sort_unstable();
    // labels increase along the order, so the places come out in order
    let places = crate::label_places::positions_of_sorted(kept.labels, &wanted);
    let mut edits: Vec<Edit> = Vec::new();
    for at in places {
        match edits.last_mut() {
            Some(edit) if edit.at + edit.removed == at => edit.removed += 1,
            _ => edits.push(Edit {
                at,
                removed: 1,
                inserted: Vec::new(),
            }),
        }
    }
    edits
}

/// `roots` and the boxes below them in tree order, each with its
/// parent (`parent` for the roots); `Declined` when one has a stacking
/// other than the default. (`plan` also declines when one already has
/// a place: a box moved out of a removed row keeps its slot.)
fn in_flow_subtrees(
    boxes: &[LayoutBox],
    stackings: &Stackings,
    parent: usize,
    roots: &[usize],
) -> Result<Vec<(usize, usize)>, Declined> {
    let mut flow = Vec::new();
    let stacked = flow_and_stacked(
        boxes,
        stackings,
        (parent, roots),
        (&mut Vec::new(), &mut flow),
    );
    if !stacked.is_empty() {
        return Err(Declined::InsertedStacked);
    }
    Ok(flow)
}

/// Boxes, each with its parent.
type Boxes = Vec<(usize, usize)>;

/// `roots`, children of `parent`, and the boxes below them, walked in
/// tree order down through boxes with the default stacking only. Each
/// such box is added to `flow` with its parent; the boxes with another
/// stacking met on the way, not descended into, are returned.
///
/// `open` is the caller's list of boxes still to visit, given empty and
/// left empty: a caller that walks once for every inserted row hands
/// the same list, and the same `flow`, to each walk.
fn flow_and_stacked(
    boxes: &[LayoutBox],
    stackings: &Stackings,
    (parent, roots): (usize, &[usize]),
    (open, flow): (&mut Boxes, &mut Boxes),
) -> Vec<(usize, usize)> {
    assert!(
        open.is_empty(),
        "boxes {open:?} were left to visit by an earlier walk"
    );
    open.extend(roots.iter().rev().map(|&slot| (slot, parent)));
    let mut stacked = Vec::new();
    while let Some((slot, parent)) = open.pop() {
        if stackings.get(slot) != Stacking::default() {
            stacked.push((slot, parent));
            continue;
        }
        flow.push((slot, parent));
        let children = boxes[slot].children.iter().rev();
        open.extend(children.map(|&child| (child, slot)));
    }
    stacked
}

/// The label of `step`, which every kept box's box and outline step has.
fn labelled(kept: &Kept<'_>, step: Step) -> crate::paint_labels::Label {
    (kept.label_of)(step).unwrap_or_else(|| {
        panic!(
            "{step:?} has no place in the kept paint order: the slot-to-step index \
             (drawn_steps.rs) is not from the kept steps (kept_order.rs); reproduce with \
             `cargo xtask test`"
        )
    })
}

/// The place of `step`, which every kept box's box and outline step has.
fn placed(place: Place<'_>, step: Step) -> usize {
    place(step).unwrap_or_else(|| {
        panic!(
            "{step:?} has no place in the kept paint order: the slot-to-step index \
             (drawn_steps.rs) is not from the kept steps (kept_order.rs); reproduce with \
             `cargo xtask test`"
        )
    })
}

#[path = "order_splice_anchors.rs"]
mod anchors;
#[cfg(test)]
#[path = "order_splice_clip_groups_tests.rs"]
mod clip_groups_tests;
#[cfg(test)]
#[path = "order_splice_removals_tests.rs"]
mod removals_tests;

#[path = "order_splice_children.rs"]
mod children;

#[path = "order_splice_top.rs"]
mod top;

#[path = "order_splice_layers.rs"]
mod layers;

#[path = "order_splice_previous.rs"]
mod previous;

#[path = "order_splice_owners.rs"]
mod owners;
use children::Children;
