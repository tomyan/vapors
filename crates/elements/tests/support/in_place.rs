//! A Document driven in the order compiled builders used before they
//! built their roots detached: each root went into the document as soon
//! as it was created, and its attributes and children followed it there.
//!
//! The same component is mounted twice, on two `InPlace` documents
//! sharing one `Placements`. The first (`learning`) runs the generated
//! code as it is. It notes each new node whose insert is not the call
//! right after its creation (a builder's root: the generated code
//! places every other element at once), and where it went, by the order
//! the node was created. The second (`replaying`) makes each of those
//! inserts at the node's creation and drops the generated insert that
//! follows. A node is named by its creation's index, or by its id when
//! the mount did not create it, since the two documents' ids part once
//! freed slots are reused.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use vapors_dom::{Event, Listeners, NodeId};
use vapors_elements::Document;

/// A node: the index of its creation, or its id when it was there before.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Named {
    Created(usize),
    Existing(NodeId),
}

/// Where a root went: its parent and the node it went before.
type Placement = (Named, Option<Named>);

/// Where each root went: its creation's index, to its placement.
pub type Placements = Rc<RefCell<BTreeMap<usize, Placement>>>;

pub struct InPlace {
    pub doc: Document,
    placements: Placements,
    replaying: bool,
    created: usize,
    /// Calls that change the document, so far.
    calls: usize,
    /// The creation index of each node made, and `calls` then; a removed
    /// node's entry stays until a new node is given its id.
    index: HashMap<NodeId, (usize, usize)>,
    /// Each creation's node, by index.
    by_index: HashMap<usize, NodeId>,
    /// Roots replaying placed at creation, whose generated insert is
    /// still to come.
    placed: HashSet<NodeId>,
    /// How many roots replaying placed at creation.
    pub moved: usize,
}

impl InPlace {
    pub fn learning(doc: Document, placements: &Placements) -> InPlace {
        InPlace::new(doc, placements, false)
    }

    pub fn replaying(doc: Document, placements: &Placements) -> InPlace {
        InPlace::new(doc, placements, true)
    }

    fn new(doc: Document, placements: &Placements, replaying: bool) -> InPlace {
        InPlace {
            doc,
            placements: Rc::clone(placements),
            replaying,
            created: 0,
            calls: 0,
            index: HashMap::new(),
            by_index: HashMap::new(),
            placed: HashSet::new(),
            moved: 0,
        }
    }

    /// The document, for a call that changes it.
    pub(super) fn doc_mut(&mut self) -> &mut Document {
        self.calls += 1;
        &mut self.doc
    }

    /// Notes `node`'s creation; replaying, places it where its twin went.
    pub(super) fn created(&mut self, node: NodeId) -> NodeId {
        let creation = self.created;
        self.index.insert(node, (creation, self.calls));
        self.by_index.insert(creation, node);
        self.created += 1;
        let placement = self.placements.borrow().get(&creation).copied();
        if let (true, Some(placement)) = (self.replaying, placement) {
            self.place_at_creation(creation, node, placement);
        }
        node
    }

    /// Places the `creation`th node where its twin's root insert went.
    fn place_at_creation(&mut self, creation: usize, node: NodeId, (parent, before): Placement) {
        let (parent, before) = (self.node(parent), before.map(|b| self.node(b)));
        assert!(
            self.in_document(parent),
            "creation {creation}: {parent:?} is not in the document"
        );
        if let Some(before) = before {
            assert_eq!(
                self.doc.parent(before),
                Some(parent),
                "creation {creation}: {before:?} is not yet under {parent:?}"
            );
        }
        vapors_dom::Dom::insert_before(&mut self.doc, parent, node, before);
        self.placed.insert(node);
        self.moved += 1;
    }

    /// Whether the generated insert of `child` is to be made: replaying,
    /// not when it was made at creation; learning, always, noting a root's.
    pub(super) fn inserts(
        &mut self,
        parent: NodeId,
        child: NodeId,
        before: Option<NodeId>,
    ) -> bool {
        if self.replaying {
            return !self.made_at_creation(parent, child, before);
        }
        self.note_root(parent, child, before);
        true
    }

    /// Replaying: whether `child`'s insert was made at its creation, which
    /// must have gone where the generated one goes.
    fn made_at_creation(&mut self, parent: NodeId, child: NodeId, before: Option<NodeId>) -> bool {
        if !self.placed.remove(&child) {
            return false;
        }
        let index = self.index[&child].0;
        let placement = self.placements.borrow()[&index];
        let here = (self.named(parent), before.map(|b| self.named(b)));
        assert_eq!(
            placement, here,
            "creation {index}: the generated insert goes elsewhere"
        );
        true
    }

    /// Learning: notes where `child` goes when it is a new node whose
    /// insert is not the call right after its creation (a builder's root).
    fn note_root(&mut self, parent: NodeId, child: NodeId, before: Option<NodeId>) {
        let fresh = self.doc.parent(child).is_none();
        let (index, at) = *self.index.get(&child).expect("a node the mount created");
        if fresh && at != self.calls {
            let placement = (self.named(parent), before.map(|b| self.named(b)));
            self.placements.borrow_mut().insert(index, placement);
        }
    }

    fn named(&self, node: NodeId) -> Named {
        self.index
            .get(&node)
            .map_or(Named::Existing(node), |&(index, _)| Named::Created(index))
    }

    fn node(&self, named: Named) -> NodeId {
        match named {
            Named::Created(index) => self.by_index[&index],
            Named::Existing(node) => node,
        }
    }

    fn in_document(&self, node: NodeId) -> bool {
        super::tree::in_document(&self.doc, node)
    }

    /// Delivers a click to `target` and its ancestors, as the document
    /// does, with no borrow held while the handlers run.
    ///
    /// # Panics
    /// When `target` is not in the tree.
    pub fn click(dom: &Rc<RefCell<InPlace>>, target: NodeId) {
        let along = dom
            .borrow()
            .listeners_along(target, "click")
            .expect("in the tree");
        let mut event = Event::new("click").at(target);
        vapors_dom::run_along(along, &mut event, |_, _| {});
    }
}
