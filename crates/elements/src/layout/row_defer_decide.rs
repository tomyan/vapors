//! Whether the box build makes a row's own box alone. A row is deferred
//! when all of these hold, each read from the tree and resolved styles;
//! any other element is built as before:
//! - its parent is a block container with at least `MIN_ROWS` element
//!   children, so the row's width is its parent's and its height its own;
//! - a box between it and the nearest horizontal scroll container clips
//!   x, so its descendants add nothing to a horizontal scroll extent;
//! - it is in flow, its margins are not negative, and every child box
//!   of it is absolutely positioned, so its intrinsic sizes are the same
//!   with and without them;
//! - the bound answers, and holds every descendant box inside the row's
//!   own border box vertically, so they add nothing to a vertical
//!   scroll extent;
//! - it is not among the rows that must show (`row_defer_seek.rs`).

use rustc_hash::{FxHashMap, FxHashSet};
use vapors_dom::NodeId;
use vapors_text::{FontBundle, FontSystem, TextBounder};

use crate::arena::Arena;
use crate::layout::row_bound::{Bounder, margins};
use crate::layout::row_record::{Place, RowRecord};
use crate::style::UsedMap;

/// A row built as its own box alone.
pub(super) struct Deferred {
    /// How far its ink reaches past its own box.
    pub(super) reach: f32,
    record: RowRecord,
}

#[path = "row_defer_list.rs"]
mod list;
#[path = "row_defer_margins.rs"]
mod margins;
#[path = "row_defer_moves.rs"]
mod moves;

use list::{long_enough, only_absolute_children};

/// A document's rows as the box build decides and records them.
#[derive(Default)]
pub(crate) struct Rows {
    /// Rows that must have their boxes: they meet their list's window.
    pub(super) built: FxHashSet<NodeId>,
    /// Built rows the last settle found off screen: still built, and
    /// decided as built, until the next update's first pass marks them.
    pub(super) leaving: FxHashSet<NodeId>,
    /// Rows that stopped being built in this update, until the build
    /// asks about each again.
    pub(super) left: FxHashSet<NodeId>,
    /// Rows built as their own box alone.
    pub(super) deferred: FxHashMap<NodeId, Deferred>,
    /// The deferred rows whose records hold a node-free instance, checked
    /// current at each pass (`check_instances`).
    pub(super) instanced: FxHashSet<NodeId>,
    /// The row each element under a deferred row is under: made when a
    /// reader first asks, dropped when the deferred rows change.
    under: Option<FxHashMap<NodeId, NodeId>>,
    /// The text context a row asked about is laid out with, made from
    /// the bundle at the first ask.
    alone: Option<FontSystem>,
    /// The parents of the rows deferred.
    pub(super) lists: FxHashSet<NodeId>,
    /// The furthest any deferred row's ink reaches past its own box,
    /// CSS pixels: the window is widened by it when rows are sought.
    pub(super) reach: f32,
    /// Each list's rows that are deferred or built, in order, and the
    /// lists whose rows changed since (`row_defer_order.rs`).
    pub(super) order: super::order::Orders,
    /// Nothing is deferred this pass: an accessibility consumer is
    /// attached, or deferral is refused (`row_defer_passes.rs`).
    blocked: bool,
    /// This pass is its update's first.
    first: bool,
    /// Where each list was at the last settle (`row_defer_expect.rs`).
    pub(super) anchors: super::expect::Anchors,
    /// Updates that took more than one pass.
    #[cfg(test)]
    pub(super) repeated: usize,
    /// Times the rows on screen were sought.
    #[cfg(test)]
    pub(super) sought: usize,
    /// Times a row was decided deferred.
    #[cfg(test)]
    pub(super) decisions: usize,
    /// A build that checks an update's is asking (`row_defer.rs`
    /// `checking`): it is answered what the update decided.
    #[cfg(debug_assertions)]
    pub(super) checking: bool,
    /// Whether each parent asked about this pass is a list.
    is_list: FxHashMap<NodeId, bool>,
    /// Each list's boxes that clip y, itself or above it
    /// (`row_defer_window.rs`), as of the pass that last asked.
    pub(super) clips: FxHashMap<NodeId, Vec<NodeId>>,
    /// The containers whose children may not go down the page in order,
    /// each with the elements whose negative margin says so
    /// (`row_defer_list.rs`): none is a list.
    pub(super) unordered: FxHashMap<NodeId, FxHashSet<NodeId>>,
    texts: TextBounder,
    bundle: Option<FontBundle>,
    scale: f32,
}

impl Rows {
    /// Before a pass of an update at `scale`.
    pub(super) fn begin(&mut self, bundle: &FontBundle, scale: f32, blocked: bool, first: bool) {
        if self.bundle.is_none() {
            self.bundle = Some(bundle.clone());
        }
        (self.scale, self.blocked, self.first) = (scale, blocked, first);
        self.is_list.clear();
    }

    #[cfg(test)]
    pub(super) fn deferred(&self) -> usize {
        self.deferred.len()
    }

    #[cfg(all(test, feature = "e712-node-free"))]
    pub(super) fn instanced_not_deferred(&self) -> usize {
        let deferred = |row: &&NodeId| self.deferred.contains_key(*row);
        self.instanced.len() - self.instanced.iter().filter(deferred).count()
    }

    /// Whether `row` is built as its own box alone.
    pub(super) fn is_deferred(&self, row: NodeId) -> bool {
        self.deferred.contains_key(&row)
    }

    pub(super) fn take_deferred(&mut self) -> Vec<NodeId> {
        self.under = None;
        self.instanced.clear();
        self.order.all_stale(&self.lists);
        self.deferred.drain().map(|(row, _)| row).collect()
    }

    /// Forgets `row` as deferred; whether it was.
    pub(super) fn built_now(&mut self, row: NodeId) -> bool {
        self.instanced.remove(&row);
        let was = self.deferred.remove(&row).is_some();
        if was {
            self.under = None;
        }
        was
    }

    /// Forgets as deferred, as a refused row is forgotten, each row
    /// whose node-free instance changed (restyled or made ordinary) with a
    /// mark on the row or the instance's root: every change to an
    /// instance marks one (`restyle_pass.rs`, the inserts of
    /// `make_ordinary`), but the mark need not reach the row in this pass
    /// (under a `display: none` ancestor its owner is above that), so the
    /// row is decided afresh whenever it is next built. A freed root's
    /// row goes with its marks or its list's order (`row_defer_order.rs`).
    ///
    /// # Panics
    /// Naming the row, the root and what differs, when a change reached
    /// an instance unmarked: its row's record would answer for values
    /// the instance no longer has.
    pub(super) fn check_instances(&mut self, arena: &Arena, marked: impl Fn(NodeId) -> bool) {
        let changed: Vec<NodeId> = self
            .instanced
            .iter()
            .copied()
            .filter(|row| self.changed_marked(arena, *row, &marked))
            .collect();
        for row in changed {
            self.refused(arena, row);
        }
    }

    /// Whether the deferred `row`'s record answers for values its
    /// instances no longer have; panics when neither it nor a changed
    /// instance's root is marked.
    fn changed_marked(&self, arena: &Arena, row: NodeId, marked: &impl Fn(NodeId) -> bool) -> bool {
        let Some(deferred) = self.deferred.get(&row) else {
            return false;
        };
        let mut changed = deferred.record.mismatched(arena).peekable();
        if changed.peek().is_none() {
            return false;
        }
        if marked(row) {
            return true;
        }
        if let Some((root, why)) = changed.find(|(root, _)| !marked(*root)) {
            panic!(
                "deferred row {row:?} holds node-free instance {root:?} with {why}, and neither is marked: \
                 a change to the instance left no mark, so the row's record answers for old values \
                 (row_defer_decide.rs check_instances, restyle_pass.rs); reproduce: cargo nextest run \
                 -p vapors-elements --features e712-node-free row_defer::tests::node_free"
            );
        }
        true
    }

    /// The deferred row `node` is an element under.
    pub(crate) fn row_of(&mut self, node: NodeId) -> Option<NodeId> {
        let deferred = &self.deferred;
        let under = self.under.get_or_insert_with(|| {
            let rows = deferred.iter();
            rows.flat_map(|(row, kept)| kept.record.elements().map(|node| (node, *row)))
                .collect()
        });
        under.get(&node).copied()
    }

    /// Where the boxes of the deferred row `row` are when its border
    /// box is `size`, laid out now when not yet.
    pub(crate) fn places(&mut self, row: NodeId, size: [f32; 2]) -> Option<std::rc::Rc<[Place]>> {
        let bundle = self.bundle.as_ref()?;
        let fonts = self
            .alone
            .get_or_insert_with(|| FontSystem::bundle_only_with(bundle.clone()));
        let record = &mut self.deferred.get_mut(&row)?.record;
        Some(record.places(size, self.scale, fonts))
    }

    /// The deferred rows of each list that now has fewer than `MIN_ROWS`
    /// element children.
    pub(super) fn no_longer_listed(&self, arena: &Arena) -> Vec<NodeId> {
        let short = |list: &&NodeId| arena.contains(**list) && !long_enough(arena, **list);
        let rows = |list: &NodeId| arena.each_child(*list).collect::<Vec<_>>();
        let deferred = |row: &NodeId| self.deferred.contains_key(row);
        self.lists
            .iter()
            .filter(short)
            .flat_map(rows)
            .filter(deferred)
            .collect()
    }

    /// Whether the build makes `node`'s own box alone: asked for every
    /// element built with its subtree.
    pub(crate) fn defers(&mut self, arena: &Arena, used: &UsedMap, node: NodeId) -> bool {
        #[cfg(debug_assertions)]
        if self.checking {
            return self.is_deferred(node);
        }
        self.note_margins(arena, used, node);
        let deferred = self.decided(arena, used, node).is_some();
        if !deferred {
            self.refused(arena, node);
        }
        deferred
    }

    /// Records `node` as deferred when it may be.
    fn decided(&mut self, arena: &Arena, used: &UsedMap, node: NodeId) -> Option<()> {
        if self.blocked || self.stays_built(used, node) {
            return None;
        }
        // a node-free instance root is bounded and recorded from its
        // template (`row_bound.rs`, `row_record_members.rs`)
        let parent = arena.get(node, "row_defer").parent?;
        if !self.listed_now(arena, used, parent) {
            return None;
        }
        let reach = self.reach_of(arena, used, node)?;
        let record = RowRecord::of(arena, used, node)?;
        let row = Deferred { reach, record };
        #[cfg(test)]
        {
            self.decisions += 1;
        }
        if row.record.has_instances() {
            self.instanced.insert(node);
        }
        self.forget_under(&row.record);
        let known = self.left.remove(&node);
        if self.deferred.insert(node, row).is_none() && !known {
            self.order.stale(parent);
        }
        self.under = None;
        self.lists.insert(parent);
        self.reach = self.reach.max(reach);
        Some(())
    }

    /// How far `node`'s ink reaches past its own box, when it may be deferred.
    fn reach_of(&mut self, arena: &Arena, used: &UsedMap, node: NodeId) -> Option<f32> {
        // margins that are not negative keep a list's rows in order down
        // the page, which the search for the rows on screen relies on
        margins(&used.get(&node)?.layout).ok()?;
        if !only_absolute_children(arena, used, node) {
            return None;
        }
        let mut bounder = Bounder {
            arena,
            used,
            bundle: self.bundle.as_ref()?,
            scale: self.scale,
            texts: &mut self.texts,
        };
        let bound = bounder.row(node).ok()?;
        let inside = bound.boxes[0] >= 0.0 && bound.boxes[1] <= bound.height;
        inside.then_some((-bound.ink[0]).max(bound.ink[1] - bound.height))
    }
}
