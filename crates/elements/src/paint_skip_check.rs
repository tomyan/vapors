//! The debug build's check of the boxes left unpainted (`paint_skip.rs`):
//! each is listed, so a later paint finds it, and a paint of every box
//! shows that none can be seen or hit.

use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::kept_box::KeptBox;
use crate::painted::Painted;

/// The slots a fresh paint leaves unpainted, each with its row's lane:
/// those of the update it is compared with.
pub(crate) type Exactly = Option<Rc<FxHashMap<usize, usize>>>;

/// The slots `painted` left unpainted; `None` when it painted every box.
pub(crate) fn exactly(painted: &Painted) -> Exactly {
    let slots = painted.unpainted.boxes().map(|left| (left.slot, left.lane));
    let slots: FxHashMap<usize, usize> = slots.collect();
    (!slots.is_empty()).then(|| Rc::new(slots))
}

/// Panics, naming the slot, unless each box `painted` holds to be left
/// unpainted has no part and is listed under the row and framed lane it
/// is in now, where a later paint looks for it, and every other box step
/// has a part.
pub(crate) fn assert_listed(painted: &Painted) {
    for left in painted.unpainted.boxes() {
        let (slot, row) = (left.slot, painted.order.clips.frame(left.slot));
        let no_part = matches!(painted.kept_boxes.get(slot), Some(None));
        let lane = painted.frames.framed_lane_of(row);
        let listed = painted.unpainted.lists(row, slot);
        assert!(
            no_part && lane.is_some() && listed == lane.map(|lane| (lane, true)),
            "box slot {slot} is held to be left unpainted, and it has a part, or is in row {row} of \
             lane {lane:?} and is listed as {listed:?} (its lane, and whether the row lists it), so \
             no paint would find it (paint_skip.rs, paint_skip_list.rs); reproduce with `cargo \
             xtask test`"
        );
    }
    for step in &painted.order.steps {
        let slot = step.index();
        let has_part = painted.kept_boxes.get(slot).is_some_and(Option::is_some);
        assert!(
            has_part || painted.unpainted.holds(slot),
            "{step:?} has no kept paint and is not held to be left unpainted, so nothing would \
             paint it: list it where it was skipped (paint_skip.rs); reproduce with `cargo xtask \
             test`"
        );
    }
}

/// Panics, naming the slot, when a box in `skipped` shows or takes the
/// pointer in `whole`, a paint that left nothing unpainted.
pub(crate) fn assert_unseen(whole: &Painted, skipped: &FxHashMap<usize, usize>) {
    for &slot in skipped.keys() {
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
