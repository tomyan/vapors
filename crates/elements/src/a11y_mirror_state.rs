//! What the a11y mirror keeps between takes (R6): the records last
//! emitted, the nodes touched since, and the index of ids. A node is
//! touched where layout reports its box built, moved or freed
//! (`touch_slots`): every setter marks the box of the element it
//! changes, so the boxes built again after an update are the elements
//! changed, each one, and the boxes freed are the elements gone or
//! hidden. An element inserted is noted as moved too
//! (`Document::note_replaced`): its box may be built the same at a new
//! place. Nothing is collected until the first take, which holds every
//! node; every box built again makes the next take hold every node too.
//! A refused take is its own state: what it took is kept for the next
//! (`keep`), so a refusal loses no change.

use vapors_dom::NodeId;

use crate::a11y_mirror::{AxMirrorNode, AxPlace, AxUpdate};
use crate::a11y_mirror_counts::AxTakeCounts;
use crate::a11y_mirror_diff::Diff;
use crate::a11y_mirror_index::AxIndex;
use crate::a11y_mirror_owner::Owner;
use crate::changed_slots::ChangedSlots;
use crate::document::Document;
use crate::layout::{Key, Slots};
use crate::node_map::{NodeMap, NodeSet};

/// What a take collects before it reads anything.
#[derive(Default)]
pub(crate) struct Touched {
    /// The nodes whose boxes were built, moved or freed since the last
    /// take.
    pub(crate) nodes: NodeSet,
    /// Nodes inserted since the last take: moved among their siblings.
    pub(crate) replaced: NodeSet,
    /// Nodes a refused take found named by an id whose element changed,
    /// to read again.
    pub(crate) renamed: NodeSet,
    /// The scroll containers whose offset as applied changed: each moves
    /// the hoisted nodes in its frame on the page (`a11y_mirror_reach`).
    pub(crate) scrolled: NodeSet,
    /// The elements removed since the last take, each subtree's every
    /// element, hidden ones included: their ids are freed with them, so
    /// the take drops their index entries by this list (4i).
    pub(crate) freed: NodeSet,
    /// The elements whose `id` or a referring attribute was written
    /// (`a11y_mirror_index::INDEXED`): with the inserted and freed ones,
    /// the only elements whose index entries can differ.
    pub(crate) indexed: NodeSet,
    /// Each framed lane whose children from one on started elsewhere,
    /// as the keys of its container's box and of that child's: kept as
    /// a range, expanded once by the take (4i (2), with 4f-3).
    pub(crate) started: Vec<(Key, Key)>,
}

pub(crate) struct AxMirror {
    /// The next take holds every node: no take yet, or every box built.
    pub(crate) all: bool,
    touched: Touched,
    /// The records last emitted, by node.
    pub(crate) records: NodeMap<AxMirrorNode>,
    /// The nodes whose record last emitted is hoisted: bounds from the
    /// viewport (`a11y_mirror_bounds.rs`).
    pub(crate) hoisted: NodeSet,
    /// The focused node as last emitted.
    pub(crate) focus: Option<NodeId>,
    index: Option<AxIndex>,
    /// What the last take did.
    pub(crate) counts: AxTakeCounts,
    /// The consumer that owns the takes, if attached.
    pub(crate) owner: Owner,
}

impl Default for AxMirror {
    fn default() -> Self {
        Self {
            all: true,
            touched: Touched::default(),
            records: NodeMap::default(),
            hoisted: NodeSet::default(),
            focus: None,
            index: None,
            counts: AxTakeCounts::default(),
            owner: Owner::default(),
        }
    }
}

impl AxMirror {
    /// Notes the boxes an update built, moved or freed, by their nodes.
    pub(crate) fn touch_slots(&mut self, changed: &ChangedSlots, slots: &Slots) {
        // a box made or unmade a containing block, or a positioned box
        // freed, can change which parent node a node's box is placed in
        // (hoisted or not) without moving it, so nothing touches it:
        // every node is read again
        if changed.every || changed.stackings.restacked {
            self.all = true;
            self.touched = Touched::default();
        }
        if self.all {
            return;
        }
        // a framed lane child that started elsewhere has not moved in
        // its frame, but its record's bounds, or its nearest nodes', are
        // from a node above it (`docs/plans/splice-layout.md`, 5.3):
        // each lane's range is kept, and the take expands it once
        // (`a11y_mirror_started.rs`). A lane dropped later in the layout:
        // placement places its rows again (`started_unframed`), and a row
        // whose rect changed is in `moved` below
        let started = changed
            .started
            .iter()
            .map(|&(container, first)| (key_of(slots, container), key_of(slots, first)));
        self.touched.started.extend(started);
        let built = changed.rebuilt.iter().chain(&changed.moved).copied();
        for key in built.filter_map(|slot| slots.key(slot)) {
            self.touched.nodes.insert(node_of(key));
        }
        for (_, key) in &changed.freed {
            self.touched.nodes.insert(node_of(*key));
        }
        let scrolled = changed
            .offsets_moved
            .iter()
            .filter_map(|&slot| slots.key(slot));
        self.touched.scrolled.extend(scrolled.map(node_of));
    }

    /// Notes `node` scrolled: its offset changed, which moves no box
    /// (its content is in its own scroll frame, IU4).
    /// An offset clamped by an update is read without this: the boxes
    /// built, moved or freed inside it reach it as their ancestor.
    pub(crate) fn touch_node(&mut self, node: NodeId) {
        if !self.all {
            self.touched.nodes.insert(node);
        }
    }

    /// Notes `node` inserted: changed, and moved among its siblings.
    fn touch_replaced(&mut self, node: NodeId) {
        if self.all {
            return;
        }
        self.touched.nodes.insert(node);
        self.touched.replaced.insert(node);
    }

    /// Notes `node`'s `id` or a referring attribute written.
    pub(crate) fn touch_indexed(&mut self, node: NodeId) {
        if !self.all {
            self.touched.indexed.insert(node);
        }
    }

    /// Notes `elements`, a removed subtree's, freed.
    fn touch_freed(&mut self, elements: Vec<NodeId>) {
        if !self.all {
            self.touched.freed.extend(elements);
        }
    }

    /// Whether nothing was touched since the last take.
    pub(crate) fn touched_nothing(&self) -> bool {
        let touched = &self.touched;
        touched.nodes.is_empty()
            && touched.renamed.is_empty()
            && touched.scrolled.is_empty()
            && touched.freed.is_empty()
            && touched.indexed.is_empty()
            && touched.started.is_empty()
    }

    /// What was touched since the last take; cleared.
    pub(crate) fn take_touched(&mut self) -> Touched {
        std::mem::take(&mut self.touched)
    }

    /// The index kept from the last take, if any, left in place.
    #[cfg(test)]
    pub(crate) fn kept_index(&self) -> Option<&AxIndex> {
        self.index.as_ref()
    }

    /// The index kept from the last take, if any.
    pub(crate) fn take_index(&mut self) -> Option<AxIndex> {
        self.index.take()
    }

    /// Keeps what a refused take took, for the next take: what it
    /// touched, the nodes it found renamed, and the index it read.
    pub(crate) fn keep(&mut self, mut touched: Touched, renamed: Vec<NodeId>, index: AxIndex) {
        touched.renamed.extend(renamed);
        touched.nodes.extend(self.touched.nodes.drain());
        touched.replaced.extend(self.touched.replaced.drain());
        touched.renamed.extend(self.touched.renamed.drain());
        touched.scrolled.extend(self.touched.scrolled.drain());
        touched.freed.extend(self.touched.freed.drain());
        touched.indexed.extend(self.touched.indexed.drain());
        touched.started.append(&mut self.touched.started);
        self.touched = touched;
        self.index = Some(index);
    }

    /// Keeps `nodes` as the records of every node, after a take of all.
    pub(crate) fn reset(&mut self, nodes: &[AxMirrorNode], index: AxIndex, focus: Option<NodeId>) {
        self.records = nodes.iter().map(|n| (n.node, n.clone())).collect();
        let hoisted = nodes.iter().filter(|n| n.hoisted);
        self.hoisted = hoisted.map(|n| n.node).collect();
        self.touched = Touched::default();
        self.all = false;
        self.index = Some(index);
        self.focus = focus;
    }

    /// Applies a take's findings to the records; the update it emits.
    pub(crate) fn apply(
        &mut self,
        diff: Diff,
        placed: Vec<AxPlace>,
        index: AxIndex,
        focus: Option<NodeId>,
    ) -> AxUpdate {
        for node in &diff.removed {
            self.records.remove(node);
            self.hoisted.remove(node);
        }
        for record in &diff.nodes {
            self.records.insert(record.node, record.clone());
            self.note_hoisted(record);
        }
        let moved = (focus != self.focus).then_some(focus);
        self.focus = focus;
        self.index = Some(index);
        AxUpdate {
            every: false,
            removed: diff.removed,
            nodes: diff.nodes,
            placed,
            focus: moved,
        }
    }
}

impl AxMirror {
    /// Keeps [`AxMirror::hoisted`] in step with `record`, just emitted.
    fn note_hoisted(&mut self, record: &AxMirrorNode) {
        if record.hoisted {
            self.hoisted.insert(record.node);
        } else {
            self.hoisted.remove(&record.node);
        }
    }
}

/// The element a box's key names, or the text's element for a text run.
/// The key of the box in `slot`, a lane child that started elsewhere or
/// its container, this update.
///
/// # Panics
/// When the slot holds no box: the lane names a slot the slots freed.
fn key_of(slots: &Slots, slot: usize) -> Key {
    slots.key(slot).unwrap_or_else(|| {
        panic!(
            "slot {slot}, a lane container or a child that started elsewhere this update, \
             holds no box: the lane names a slot the slots freed (layout/lane_write.rs \
             `write_laid`, a11y_mirror_state.rs `touch_slots`); reproduce with \
             `cargo xtask test`"
        )
    })
}

fn node_of(key: Key) -> NodeId {
    match key {
        Key::Element(node) | Key::Text(node, _) => node,
    }
}

impl Document {
    /// Notes `node` inserted into the tree, for
    /// [`Document::take_changed`] and for the a11y mirror.
    pub(crate) fn note_replaced(&mut self, node: NodeId) {
        self.note_change();
        self.ax.touch_replaced(node);
    }

    /// Notes the elements of `node`'s subtree, about to be removed and
    /// freed, for the next take's index; nothing before the first take,
    /// which scans.
    pub(crate) fn note_freed(&mut self, node: NodeId) {
        if !self.ax.all {
            // a compact row's members are freed with it, and a scan read them
            let elements = self.elements_under(node);
            self.ax.touch_freed(elements);
        }
    }
}
