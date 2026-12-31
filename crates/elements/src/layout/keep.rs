//! Taffy's work kept between updates (F2c S7, IU3). The boxes under
//! marked elements are built again (`rebuild`); a rebuilt box whose
//! style, content and children are those of the last update's box in
//! its slot, at the same display scale, with every child unchanged too,
//! takes that box's cache, layout and asked inputs, so Taffy lays out
//! only the changed boxes and their ancestors.
//!
//! One part of a style is not compared by value: a `calc()` with a %
//! term is a handle, the address of a computed `Calc`. An element
//! restyled this update has new computed styles, and a freed address
//! can be reused, so a changed calc could compare equal to the old
//! one. Such an element's box is lent nothing when its style holds a
//! calc (`may_keep`); an element not restyled keeps the very styles the
//! handles point into. An absolute or fixed box is never lent: its
//! containing block lies outside its subtree.

use taffy::{Layout, Point, Position};
use vapors_dom::NodeId;

use super::boxes::{Content, LayoutBox};
use super::marks::Marks;
use super::slots::{Key, Placed, Slots};
use crate::text_marks::TextMarks;

/// The boxes laid out by the last update, in their slots, at its scale.
#[derive(Default)]
#[cfg_attr(
    test,
    expect(
        clippy::struct_excessive_bools,
        reason = "the bools past the first are test-only seams (lanes, regions, reuse, a forced collision), each set alone by the tests that need it"
    )
)]
pub(crate) struct KeptBoxes {
    pub(super) scale: f32,
    pub(super) placed: Placed,
    /// What changed since: the boxes the next update builds again.
    pub(crate) marks: Marks,
    /// The focused field's caret and selection the kept boxes show.
    pub(super) text_marks: Option<(NodeId, TextMarks)>,
    /// Debug builds skip `layout_check.rs` (`Document::skip_layout_check`).
    #[cfg(debug_assertions)]
    pub(crate) skip_layout_check: bool,
    /// The in-crate lane tests lay their pages out by Taffy alone, so
    /// that each lane mirror is compared with Taffy's answers rather
    /// than a lane's (`layout/lane_page.rs`).
    #[cfg(test)]
    pub(crate) lanes_off: bool,
    /// The slots the last update laid out rather than read from their
    /// cache (`Written::laid_out`): what the width-free tests read.
    #[cfg(test)]
    pub(crate) last_laid_out: Vec<usize>,
    /// Regions off: the tests' reference page, laid out as main lays it
    /// out (test only; every other layout honours the compiler's hints).
    #[cfg(test)]
    pub(crate) regions_off: bool,
    /// A region root in a subtree alike to an earlier one is evaluated
    /// rather than given a copy of the earlier root's record (test only:
    /// the tests that count evaluations per row).
    #[cfg(test)]
    pub(crate) region_reuse_off: bool,
    /// Each region root's record, and each member's root (b2), kept
    /// from the layout that last laid the region out (`region_held.rs`);
    /// shared with the last paint, which reads members' places through it
    /// (`painted_members.rs`), and copied when changed while shared.
    pub(crate) regions: std::rc::Rc<super::region::held::Regions>,
    /// The row program's shape of each region root it answers for
    /// (`region_row.rs`), kept until the root's box is built again or
    /// its record goes; lent to each layout's evaluator.
    pub(crate) region_rows: crate::node_map::NodeMap<super::region::row::Shape>,
    /// Each node-free root's last layout run, its inputs and answer
    /// (E712), kept as `region_rows` are: until the root's box is built
    /// again or its record goes; lent to each layout's evaluator.
    pub(crate) node_free_runs: crate::node_map::NodeMap<(taffy::LayoutInput, taffy::LayoutOutput)>,
    /// Whether a hinted element that could stand as a region was ever
    /// built: the guard was asked of it past its style pre-check
    /// (`region_build.rs` `hinted_root`). Never cleared.
    pub(crate) region_candidates: bool,
    /// How many updates walked from their marks to region roots
    /// (`region_marks.rs`).
    #[cfg(test)]
    pub(crate) region_mark_walks: usize,
    /// How many layouts made a region evaluator
    /// (`update_layout_regions.rs`).
    #[cfg(test)]
    pub(crate) region_evaluators: usize,
    /// What the region evaluator did in the last update.
    pub(crate) region_counts: super::region::nested::NestedCounts,
    /// Whether `region_counts` holds an evaluator's counts, to be reset
    /// by the next update that makes none (`update_layout_regions.rs`
    /// `reset_region_counts`).
    pub(crate) region_counted: bool,
    /// Every region root's fingerprint the same (test only): a forced
    /// collision, which the member walk must still refuse.
    #[cfg(test)]
    pub(crate) region_fingerprints_collide: bool,
    /// The build guard's builds from this update's box build, taken by
    /// its layout (`region_nested_keep.rs`).
    pub(crate) guard_built: rustc_hash::FxHashMap<vapors_dom::NodeId, Vec<super::LayoutBox>>,
}

impl KeptBoxes {
    /// The kept boxes' per-slot lists (`Placed::slot_lists`).
    #[cfg(test)]
    pub(crate) fn slot_lists(&self) -> Vec<(&'static str, usize, usize)> {
        self.placed.slot_lists()
    }

    /// Whether boxes are kept for the next update to build on: none when
    /// nothing is shown (html `display: none`), and then every update
    /// builds afresh (`rebuild.rs`).
    pub(crate) fn holds_boxes(&self) -> bool {
        !self.placed.boxes.is_empty()
    }

    /// The slot `node`'s element box holds, if it has one.
    pub(crate) fn slot_of(&self, node: NodeId) -> Option<usize> {
        self.placed.slots.of(super::Key::Element(node))
    }

    /// The elements among the children of the framed lane of the box
    /// keyed `container`, from the one keyed `first` on, as the boxes
    /// stand now; `None` when either box or the lane is gone, or the lane no
    /// longer holds `first`.
    pub(crate) fn lane_nodes_from(
        &self,
        (container, first): (super::Key, super::Key),
    ) -> Option<Vec<NodeId>> {
        let slots = &self.placed.slots;
        let (container, first) = (slots.of(container)?, slots.of(first)?);
        let children = self.placed.lanes.borrow().children_from(container, first)?;
        // a text run that is a lane child is its container's text: its
        // container's nodes did not start elsewhere
        let keys = children.into_iter().filter_map(|slot| slots.key(slot));
        let elements = keys.filter_map(|key| match key {
            super::Key::Element(node) => Some(node),
            super::Key::Text(..) => None,
        });
        Some(elements.collect())
    }
}

impl KeptBoxes {
    /// Keeps `placed`, laid out at `scale`, for the next update: the
    /// boxes `built` this update are kept from now, and every other box
    /// was kept already. Returns how many boxes it marked.
    ///
    /// # Panics
    /// A debug build, when a held box is not kept after: `built` is not
    /// every slot `rebuild` built.
    pub(crate) fn keep(&mut self, mut placed: Placed, scale: f32, built: &[usize]) -> usize {
        let mut marked = 0;
        for &slot in built {
            placed.boxes[slot].kept = true;
            marked += 1;
        }
        debug_assert!(
            placed
                .boxes
                .iter()
                .all(|b| b.kept || matches!(b.content, Content::Vacant)),
            "a box built this update is not among the built slots, so it is not kept: \
             `KeptBoxes::keep` is given a list other than `ChangedSlots::rebuilt`, or \
             `rebuild` reports a slot short; `cargo test -p vapors-elements` reproduces it"
        );
        (self.placed, self.scale) = (placed, scale);
        marked
    }

    /// `built`, boxes in pre-order, placed into the kept boxes' slots
    /// (`Slots::place`).
    pub(crate) fn place(&self, built: Vec<LayoutBox>) -> Placed {
        self.placed.slots.place(built)
    }

    /// The kept box of `node`, an element.
    pub(crate) fn element(&self, node: NodeId) -> Option<&LayoutBox> {
        let slot = self.placed.slots.of(Key::Element(node))?;
        Some(&self.placed.boxes[slot])
    }

    /// Gives each unchanged box in `placed` its kept cache and layout,
    /// except an element's for which `may_keep` says no; returns how
    /// many.
    pub(crate) fn lend(
        &self,
        placed: &mut Placed,
        scale: f32,
        may_keep: &dyn Fn(NodeId) -> bool,
    ) -> usize {
        let nothing = self.placed.boxes.is_empty() || placed.boxes.is_empty();
        if nothing || self.scale.to_bits() != scale.to_bits() {
            return 0;
        }
        let (old, old_boxes) = (&self.placed.slots, &self.placed.boxes);
        let before = |at: usize| Some((old.key(at)?, old_boxes.get(at)?));
        // the boxes lent to are placed with no lane yet, so each layout
        // lent is where Taffy put it, its lane's start added back
        let lanes = self.placed.lanes.borrow();
        let located = |at: usize, layout: &Layout| lanes.taffy_location(at, layout);
        let mut lender = Lender {
            before: &before,
            new: &placed.slots,
            may_keep,
            located: &located,
            lent: 0,
            visited: 0,
        };
        lender.lend_from(&mut placed.boxes, 0);
        lender.lent
    }
}

/// What lending compares against.
pub(super) struct Lender<'a> {
    /// The last update's key and box in a slot.
    pub(super) before: &'a dyn Fn(usize) -> Option<(Key, &'a LayoutBox)>,
    pub(super) new: &'a Slots,
    pub(super) may_keep: &'a dyn Fn(NodeId) -> bool,
    /// Where a lent layout in a slot puts its box.
    pub(super) located: &'a dyn Fn(usize, &Layout) -> Point<f32>,
    pub(super) lent: usize,
    /// The boxes lending visited, lent or not.
    pub(super) visited: usize,
}

impl Lender<'_> {
    /// Lends to `at` and below; whether `at`'s subtree was unchanged.
    /// A key keeps its slot, so a box is unchanged only where the last
    /// update's box in its slot had its key, and its children are
    /// unchanged when they hold the same slots and are unchanged too.
    /// A kept box, which a shallow owner kept in its slot, keeps its
    /// cache and layout.
    pub(super) fn lend_from(&mut self, boxes: &mut [LayoutBox], at: usize) -> bool {
        self.visited += 1;
        if boxes[at].kept {
            return true;
        }
        // by index, not over a copy of the list: lending to a child
        // does not change which children its parent has
        let mut clean = true;
        for child_at in 0..boxes[at].children.len() {
            let child = boxes[at].children[child_at];
            clean &= self.lend_from(boxes, child);
        }
        let Some((key, before)) = (self.before)(at) else {
            return false;
        };
        if Some(key) != self.new.key(at) {
            return false;
        }
        // An absolute or fixed box is placed against a containing block
        // outside its subtree, which may have changed, so it is laid
        // out again, and with it every ancestor up to that block, which
        // then hoists it afresh (Taffy calls add_hoisted_children only
        // for a block it lays out).
        let in_flow = !matches!(
            boxes[at].style.position,
            Position::Absolute | Position::Fixed
        );
        let keepable = in_flow
            && match boxes[at].content {
                Content::Element(node) => (self.may_keep)(node),
                Content::Text(_) => true,
                Content::Vacant => unreachable!("slot {at} is vacant, and no box's child"),
            };
        if !(clean
            && before.children == boxes[at].children
            && keepable
            && super::shared_style::same(&before.style, &boxes[at].style)
            && before.fixed_text == boxes[at].fixed_text
            && before.content == boxes[at].content
            && before.natural == boxes[at].natural
            // a region root's answers come from its evaluator, which
            // records it: a box that was no region root (a deferred row's
            // box alone) lends none to one that is (the row built as a
            // node-free root), nor one that was to one that is not
            && before.region == boxes[at].region)
        {
            return false;
        }
        boxes[at].cache = before.cache.clone();
        boxes[at]
            .width_free_answers
            .clone_from(&before.width_free_answers);
        boxes[at].layout = before.layout;
        boxes[at].layout.location = (self.located)(at, &before.layout);
        boxes[at].asked.clone_from(&before.asked);
        boxes[at].asked_overflowed = before.asked_overflowed;
        boxes[at].baseline_row_reused = before.baseline_row_reused;
        self.lent += 1;
        true
    }
}

#[cfg(test)]
#[path = "keep_tests.rs"]
mod tests;
