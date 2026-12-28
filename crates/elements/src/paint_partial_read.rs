//! Which changed slots a partial paint paints again, shifts or keeps
//! (`paint_partial.rs`): each rebuilt, moved or reclipped slot's kept
//! part read against what its box reads now.

use crate::changed_slots::ChangedSlots;
use crate::kept_box::BoxFrom;
use crate::kept_order::KeptOrder;
use crate::kept_shift::Shift;
use crate::layout::{BoxRect, Content, LayoutBox};
use crate::paint::PaintInput;
use crate::paint_order::Step;
use crate::paint_skip::Skips;
use crate::painted::Painted;
use crate::slot_set::SlotSet;

/// What reading a changed slot's kept part found.
enum Read {
    /// Made from what the box reads now: kept in place.
    Kept,
    /// Made from a rect the box moved from: shifted to the new one.
    Shifted(Shift),
    /// Made from other values, or none kept: painted again from these.
    Again(BoxFrom),
}

/// The slots to paint again, each with what it reads now, and the
/// shifts of those to shift: every box step's when nothing is kept,
/// else each changed or reclipped slot whose box was built again or
/// whose part was made from other values, but those left unpainted, and
/// with the boxes left before whose row is near now (`paint_skip.rs`),
/// and the slots of the boxes this paint leaves unpainted, whose
/// visibility is noted after the dropped parts leave.
/// Notes how many kept parts that read and kept.
pub(crate) fn to_paint(
    order: &KeptOrder,
    (boxes, rects): (&[LayoutBox], &[BoxRect]),
    (changed, kept): (&ChangedSlots, bool),
    painted: &mut Painted,
    input: &PaintInput<'_>,
) -> (Vec<(usize, BoxFrom)>, Vec<Shift>, Vec<usize>) {
    let scale = input.scale;
    crate::paint_skip::freed(painted, &changed.freed);
    let mut skips = Skips::new((boxes, rects, order), input, kept);
    let slots = candidates(order, changed, !kept, &mut painted.candidate_slots);
    let shown = slots
        .into_iter()
        .filter(|&slot| !matches!(boxes[slot].content, Content::Vacant));
    let (mut again, mut shifts) = (Vec::new(), Vec::new());
    for slot in shown {
        let clip = (order.clips.own(slot), order.clips.frame(slot));
        let from = BoxFrom::of((boxes, rects), clip, slot);
        match read(slot, from, boxes, painted, (scale, input.regions)) {
            Read::Kept => painted.parts_visited_kept += 1,
            Read::Shifted(shift) => shifts.push(shift),
            Read::Again(from) if skips.skip(slot, &from, painted) => {}
            Read::Again(from) => again.push((slot, from)),
        }
    }
    let left = skips.left();
    again.extend(skips.revealed(&again, painted));
    (again, shifts, left)
}

/// Whether slot `slot`'s kept part, if its box was kept, shows `from`,
/// shifts to it, or is painted again.
fn read(
    slot: usize,
    from: BoxFrom,
    boxes: &[LayoutBox],
    painted: &Painted,
    at: (f32, Option<&crate::layout::region::held::Regions>),
) -> Read {
    let part = painted.kept_boxes.get(slot).and_then(Option::as_ref);
    let Some(part) = part.filter(|_| boxes[slot].kept) else {
        return Read::Again(from);
    };
    if part.from == from {
        return Read::Kept;
    }
    match Shift::of_box((slot, part), &boxes[slot], from, at) {
        Some(shift) => Read::Shifted(shift),
        None => Read::Again(from),
    }
}

/// Every box step's slot when `fresh`, else the rebuilt, moved and
/// reclipped slots, each once, in ascending order, gathered in `seen`
/// (empty, and left empty).
fn candidates(
    order: &KeptOrder,
    changed: &ChangedSlots,
    fresh: bool,
    seen: &mut SlotSet,
) -> Vec<usize> {
    if fresh {
        let own = |step: &Step| matches!(step, Step::Box(_)).then(|| step.index());
        return order.steps.iter().filter_map(own).collect();
    }
    assert!(
        seen.is_empty(),
        "the candidate set kept by `Painted` held slots from an earlier paint: \
         `candidates` (paint_partial_read.rs) must drain it before returning"
    );
    let changed = changed.rebuilt.iter().chain(&changed.moved);
    let mut slots = Vec::new();
    for &slot in changed.chain(&order.redone) {
        seen.insert(slot);
    }
    seen.drain_sorted(&mut slots);
    slots
}
