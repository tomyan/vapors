//! The debug build's check of the boxes left unpainted (`paint_skip.rs`):
//! each is listed, so a later paint finds it, and a paint of every box
//! shows that none can be seen or hit.

use std::rc::Rc;

use rustc_hash::FxHashSet;

use crate::kept_box::KeptBox;
use crate::painted::Painted;

/// The slots a fresh paint leaves unpainted: those of the update it is
/// compared with.
pub(crate) type Exactly = Option<Rc<FxHashSet<usize>>>;

/// The slots `painted` left unpainted; `None` when it painted every box.
pub(crate) fn exactly(painted: &Painted) -> Exactly {
    let unpainted = |slot: usize, row: usize| {
        let held = painted.kept_boxes.get(slot);
        held.is_some_and(Option::is_none) && painted.order.clips.frame(slot) == row
    };
    let slots: FxHashSet<usize> = (painted.unpainted.iter())
        .flat_map(|(&row, slots)| slots.iter().map(move |&slot| (slot, row)))
        .filter(|&(slot, row)| unpainted(slot, row))
        .map(|(slot, _)| slot)
        .collect();
    (!slots.is_empty()).then(|| Rc::new(slots))
}

/// Panics, naming the step, when a step of `painted` has no part and its
/// box is not listed as unpainted: nothing would paint it.
pub(crate) fn assert_listed(painted: &Painted) {
    let listed = exactly(painted);
    for step in &painted.order.steps {
        let slot = step.index();
        let held = painted.kept_boxes.get(slot).is_some_and(Option::is_some);
        assert!(
            held || listed.as_ref().is_some_and(|slots| slots.contains(&slot)),
            "{step:?} has no kept paint and is not listed as left unpainted, so nothing would \
             paint it: list it where it was skipped, or paint it when its row or frame changes \
             (paint_skip.rs); reproduce with `cargo xtask test`"
        );
    }
}

/// Panics, naming the slot, when a box in `skipped` shows or takes the
/// pointer in `whole`, a paint that left nothing unpainted.
pub(crate) fn assert_unseen(whole: &Painted, skipped: &FxHashSet<usize>) {
    for &slot in skipped {
        if let Some(Some(kept)) = whole.kept_boxes.get(slot) {
            assert_no_item_shows(whole, slot, kept);
            assert_no_hit(whole, slot, kept);
        }
    }
}

fn assert_no_item_shows(whole: &Painted, slot: usize, kept: &KeptBox) {
    let at = whole.frames.at(kept.from.frame);
    let view = (at.device_clip).expect("a lane whose frame has no clip leaves no row unpainted");
    for item in kept.all_items() {
        let bounds = whole.frames.item_at(at, item, None).0.bounds();
        let ink = bounds.intersection(view);
        assert!(
            ink.right <= ink.left || ink.bottom <= ink.top,
            "box slot {slot} was left unpainted and its {item:?} shows at {ink:?} in the view \
             {view:?}: its reach is counted too small (paint_skip_reach.rs) or its row was not \
             found near (paint_skip.rs); reproduce with `cargo xtask test`"
        );
    }
}

fn assert_no_hit(whole: &Painted, slot: usize, kept: &KeptBox) {
    for &(node, rect) in kept.own.hits.iter() {
        let hit = whole.frames.hit(kept.from.frame, rect);
        assert!(
            hit.width <= 0.0 || hit.height <= 0.0,
            "box slot {slot} was left unpainted and {node:?} takes the pointer at {hit:?}: its row \
             was not found near (paint_skip.rs); reproduce with `cargo xtask test`"
        );
    }
}
