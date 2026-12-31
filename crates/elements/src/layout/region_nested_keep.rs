//! A region root's members built once an update (E606-W7): the build
//! guard's build serves the root's first ask, and after a size query the
//! nested tree's own parts (the boxes with their Taffy caches, lanes,
//! stale slots, asides and likenesses) are kept for the root's next ask,
//! as a kept subtree's boxes would be in the outer tree. They are
//! released at the root's final layout, and whatever is left unasked at
//! the end of the layout (a root that took a copy, for one).

use std::cell::RefCell;

use rustc_hash::{FxHashMap, FxHashSet};
use vapors_dom::NodeId;

use super::NestedBoxes;
use crate::layout::lane_layout::LaneCounts;
use crate::layout::lane_set::Lanes;
use crate::layout::layout_box::LayoutBox;
use crate::layout::region_eval::RegionShared;
use crate::layout::tree::BoxTree;

/// The build guard's builds, by admitted root, from box build to layout;
/// and the roots it admitted this build, for a later root that repeats
/// one (`region_repeat.rs`).
#[derive(Default)]
pub(crate) struct GuardBuilt(
    RefCell<FxHashMap<NodeId, Vec<LayoutBox>>>,
    RefCell<super::super::repeat::Admitted>,
    /// Whether the guard was asked of a hinted element this build, past
    /// its style pre-check (`region_build.rs` `hinted_root`).
    std::cell::Cell<bool>,
    LateRefused,
);

/// The compact roots layout refused after the style pass admitted them
/// (`region_build.rs` `refuse_late`), each with why: drained once, by
/// the box build into its result (`Document::rebuilt`), so the list
/// never outlives the build. Any other build that meets one panics when
/// it is dropped, in every build: a refusal is never dropped unhandled.
#[derive(Default)]
pub(crate) struct LateRefused(RefCell<Vec<(NodeId, String)>>);

impl Drop for LateRefused {
    fn drop(&mut self) {
        let left = self.0.get_mut();
        // an unwinding panic already says what went wrong
        assert!(
            left.is_empty() || std::thread::panicking(),
            "layout refused compact rows late in a build that does not hand them to the update: {left:?}; \
             only Document::rebuilt drains them (update_late.rs); reproduce: cargo nextest run -p \
             vapors-elements instance::"
        );
    }
}

impl GuardBuilt {
    pub(crate) fn hold(&self, root: NodeId, boxes: Vec<LayoutBox>) {
        self.0.borrow_mut().insert(root, boxes);
    }

    /// Notes `root`, built again and admitted as a repeat, with no build
    /// held: an empty build, which `hold_guard_builds` reads as none.
    pub(crate) fn hold_repeat(&self, root: NodeId) {
        self.0.borrow_mut().insert(root, Vec::new());
    }

    /// Notes that a hinted element that could stand was built.
    pub(crate) fn note_candidate(&self) {
        self.2.set(true);
    }

    pub(crate) fn candidate(&self) -> bool {
        self.2.get()
    }

    /// Whether `root` was admitted in this build.
    pub(crate) fn holds(&self, root: NodeId) -> bool {
        self.0.borrow().contains_key(&root)
    }

    pub(crate) fn admitted(&self) -> std::cell::Ref<'_, super::super::repeat::Admitted> {
        self.1.borrow()
    }

    pub(crate) fn admitted_mut(&self) -> std::cell::RefMut<'_, super::super::repeat::Admitted> {
        self.1.borrow_mut()
    }

    /// Notes `root` refused late for `why` (`region_build.rs`), once: a
    /// build may ask of a root more than once.
    pub(crate) fn refuse_late(&self, root: NodeId, why: String) {
        let mut refused = self.3.0.borrow_mut();
        if refused.iter().all(|(noted, _)| *noted != root) {
            refused.push((root, why));
        }
    }

    /// The roots refused late this build, taken: the box build's alone
    /// (`Document::rebuilt`).
    pub(crate) fn take_late(&self) -> Vec<(NodeId, String)> {
        std::mem::take(&mut *self.3.0.borrow_mut())
    }

    pub(crate) fn take(&self) -> FxHashMap<NodeId, Vec<LayoutBox>> {
        std::mem::take(&mut *self.0.borrow_mut())
    }

    /// Holds `built` in place of whatever is held, which is dropped.
    #[cfg(debug_assertions)]
    pub(crate) fn put_back(&self, built: FxHashMap<NodeId, Vec<LayoutBox>>) {
        *self.0.borrow_mut() = built;
    }
}

/// What a nested tree owns, kept between a root's asks.
#[derive(Default)]
pub(super) struct TreeParts {
    pub(super) lanes: Lanes,
    pub(super) stale: FxHashSet<usize>,
    pub(super) written: crate::layout::Written,
    pub(super) disowned: usize,
    pub(super) lane_counts: LaneCounts,
    pub(super) asides: crate::layout::lane_aside::Asides,
    pub(super) alike: crate::layout::alike::Alike,
    pub(super) shells: crate::layout::block_shell::Shells,
}

impl TreeParts {
    /// The parts of a tree over `boxes` just built: every slot stale.
    pub(super) fn fresh(boxes: &[LayoutBox]) -> Self {
        Self {
            stale: (0..boxes.len()).collect(),
            alike: crate::layout::alike::Alike::off(),
            ..Self::default()
        }
    }

    /// A box tree over `boxes` alone with these parts, sharing the outer
    /// layout's text and calcs, `lanes` lent to it.
    pub(super) fn tree<'t>(
        self,
        boxes: Vec<LayoutBox>,
        shared: RegionShared<'t>,
        lanes: &'t mut Lanes,
    ) -> BoxTree<'t> {
        let RegionShared {
            fonts,
            cache,
            scale,
            calcs,
            lanes_enabled,
        } = shared;
        BoxTree {
            boxes: crate::slot_list::SlotList::lent(boxes),
            fonts,
            cache,
            scale,
            calcs,
            written: self.written,
            calls: 0,
            disowned: self.disowned,
            lanes,
            lanes_enabled,
            stale: self.stale,
            lane_counts: self.lane_counts,
            asides: self.asides,
            under_many: 0,
            alike: self.alike,
            shells: self.shells,
            regions: None,
            row_programs: false,
        }
    }

    /// `tree`'s boxes and parts, its lanes left to the lender.
    pub(super) fn taken_back(tree: BoxTree<'_>) -> (Vec<LayoutBox>, Self) {
        let parts = Self {
            lanes: Lanes::default(),
            stale: tree.stale,
            written: tree.written,
            disowned: tree.disowned,
            lane_counts: tree.lane_counts,
            asides: tree.asides,
            alike: tree.alike,
            shells: tree.shells,
        };
        (tree.boxes.taken_back(), parts)
    }
}

/// A root's boxes held between asks.
#[expect(
    clippy::large_enum_variant,
    reason = "a Held lives in a map only between a root's asks in one layout; boxing the parts would add an allocation per size query"
)]
enum Held {
    /// As the build guard built them, not yet asked.
    Built(Vec<LayoutBox>),
    /// Asked a size query: the boxes with their caches, and the parts.
    Sized(Vec<LayoutBox>, TreeParts),
}

impl Held {
    fn bytes(&self) -> usize {
        let (Self::Built(boxes) | Self::Sized(boxes, _)) = self;
        boxes.capacity() * size_of::<LayoutBox>()
    }
}

/// The roots holding boxes, and the bytes their storage holds.
#[derive(Default)]
pub(super) struct HeldRoots {
    roots: FxHashMap<NodeId, Held>,
    bytes: usize,
}

impl NestedBoxes<'_> {
    /// Holds the build guard's builds for the roots' first asks, and
    /// drops the row shape kept of each: it was read from the last box.
    pub(crate) fn hold_guard_builds(&mut self, built: FxHashMap<NodeId, Vec<LayoutBox>>) {
        for (root, boxes) in built {
            // its box was built again: what was read of the last is stale
            self.rows.remove(&root);
            self.node_free_runs.remove(&root);
            if boxes.is_empty() {
                // a repeat (`GuardBuilt::hold_repeat`): no build to hold
                self.counts.repeats += 1;
                continue;
            }
            self.counts.guard_member_boxes += boxes.len() - 1;
            self.put(root, Held::Built(boxes));
        }
    }

    /// `root`'s boxes and tree parts for an ask: those held, else built.
    pub(super) fn taken(&mut self, root: NodeId) -> (Vec<LayoutBox>, TreeParts) {
        let held = self.held.roots.remove(&root);
        self.held.bytes -= held.as_ref().map_or(0, Held::bytes);
        match held {
            Some(Held::Built(boxes)) => {
                self.counts.guard_builds_used += 1;
                let parts = TreeParts::fresh(&boxes);
                (boxes, parts)
            }
            Some(Held::Sized(boxes, parts)) => (boxes, parts),
            None => {
                let boxes = self.built(root);
                let parts = TreeParts::fresh(&boxes);
                (boxes, parts)
            }
        }
    }

    /// Drops the guard build of `root`, which took a copy of an alike
    /// root's answers; should it be asked after all, it is built then.
    pub(super) fn drop_at_copy(&mut self, root: NodeId) {
        if let Some(held) = self.held.roots.remove(&root) {
            self.held.bytes -= held.bytes();
            self.counts.dropped_at_copy += 1;
        }
    }

    /// Keeps `root`'s boxes and parts after a size query.
    pub(super) fn keep_sized(&mut self, root: NodeId, boxes: Vec<LayoutBox>, parts: TreeParts) {
        self.put(root, Held::Sized(boxes, parts));
    }

    fn put(&mut self, root: NodeId, held: Held) {
        self.held.bytes += held.bytes();
        if let Some(replaced) = self.held.roots.insert(root, held) {
            self.held.bytes -= replaced.bytes();
        }
        let counts = &mut self.counts;
        counts.held_roots_peak = counts.held_roots_peak.max(self.held.roots.len());
        counts.held_bytes_peak = counts.held_bytes_peak.max(self.held.bytes);
    }

    /// Drops what no final layout asked for, counted.
    pub(crate) fn finish_held(&mut self) {
        self.counts.kept_dropped_unasked += self.held.roots.len();
        self.held = HeldRoots::default();
    }
}
