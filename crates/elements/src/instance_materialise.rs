//! A node-free instance made ordinary in place (E712 R4): a mutating
//! call that names one of its descendants, or changes its root's
//! children, first builds the descendants as the ordinary mount builds
//! them, each in its reserved slot so its id does not change, and
//! inserts them under the root through the ordinary attached path,
//! which marks what they restyle and rebuild. The row stays ordinary
//! from then on.

use vapors_dom::{NodeId, StyleKey};

use crate::document::Document;
use crate::node::{Element, Kind, Node};

impl Document {
    /// Creates a keyed element as `create_keyed_element` does, in the
    /// reserved slot `at` when given (its id kept), else a new slot.
    pub(crate) fn create_keyed_at(&mut self, key: &'static StyleKey, at: Option<NodeId>) -> NodeId {
        let attributes = self.keyed_texts.of(key);
        let node = Node::new(Kind::Element(Element::keyed(key, attributes)));
        let node = self.insert_or_fill(node, at);
        if let Some(refusal) = self.sheets.keyed_refusal(key) {
            self.refuse(node, format!("create_keyed_element: {refusal}"));
        }
        node
    }

    /// A text node in the reserved slot `at` when given, else a new one.
    pub(crate) fn create_text_at(&mut self, text: &str, at: Option<NodeId>) -> NodeId {
        self.insert_or_fill(Node::new(Kind::Text(text.to_owned())), at)
    }

    fn insert_or_fill(&mut self, node: Node, at: Option<NodeId>) -> NodeId {
        let Some(id) = at else {
            return self.arena.insert(node);
        };
        self.arena.fill(id, node);
        id
    }

    /// Makes the node-free instance `node` belongs to ordinary when
    /// `node` is one of its descendants; any other node is left as it is.
    /// An unknown or stale `node` panics naming `call`.
    #[cfg(feature = "e712-node-free")]
    pub(crate) fn make_ordinary_for(&mut self, node: NodeId, call: &str) {
        // `reserved_of` skips the check while no id is reserved, and the
        // mutation's own reads would then name another call
        if !self.arena.any_reserved() {
            let _ = self.arena.get(node, call);
            return;
        }
        if let Some((root, _)) = self.arena.reserved_of(node, call) {
            let root = self.arena.id_at(root);
            self.make_ordinary(root);
        }
    }

    /// Without the proof mode no id is reserved (`set_node_free_proof`).
    #[cfg(not(feature = "e712-node-free"))]
    #[inline(always)]
    #[allow(clippy::unused_self)] // a method so its call sites read the same in both builds
    pub(crate) fn make_ordinary_for(&mut self, _node: NodeId, _call: &str) {}

    /// `insert_before`'s ids: a node-free `parent` gains a child, so it
    /// is made ordinary as a descendant named by any of the three is.
    #[cfg(feature = "e712-node-free")]
    pub(crate) fn make_ordinary_around(
        &mut self,
        parent: NodeId,
        child: NodeId,
        before: Option<NodeId>,
    ) {
        for node in [Some(parent), Some(child), before].into_iter().flatten() {
            self.make_ordinary_for(node, "insert_before");
        }
        // a reserved parent is a node now
        if self.is_node_free(parent) {
            self.make_ordinary(parent);
        }
    }

    /// See the other `make_ordinary_around`.
    #[cfg(not(feature = "e712-node-free"))]
    #[inline(always)]
    #[allow(clippy::unused_self)] // a method so its call sites read the same in both builds
    pub(crate) fn make_ordinary_around(&mut self, _: NodeId, _: NodeId, _: Option<NodeId>) {}

    /// Makes every node-free instance in the document ordinary.
    #[cfg(feature = "e712-node-free")]
    pub(crate) fn make_every_instance_ordinary(&mut self) {
        for root in self.node_free_root_ids() {
            self.make_ordinary(root);
        }
    }

    /// See the other `make_every_instance_ordinary`.
    #[cfg(not(feature = "e712-node-free"))]
    #[inline(always)]
    #[allow(clippy::unused_self)] // a method so its call sites read the same in both builds
    pub(crate) fn make_every_instance_ordinary(&mut self) {}

    /// Builds the descendants of the node-free instance at `root` in
    /// their reserved slots and inserts them; `take_node_free` clears
    /// the styles and views the node-free path kept.
    #[cfg(feature = "e712-node-free")]
    fn make_ordinary(&mut self, root: NodeId) {
        let (template, record, reserved) = self.take_node_free(root);
        assert_eq!(
            reserved.len(),
            template.nodes.len() - 1,
            "make_ordinary: {root:?} holds a reserved id for each template node after the root (Document::reserve_descendants)"
        );
        let mut made = Vec::with_capacity(template.nodes.len());
        made.push(root);
        let mut tops = Vec::new();
        for (node, &at) in template.nodes[1..].iter().zip(reserved.iter()) {
            let id = self.template_node(&node.kind, &record, Some(at));
            let parent = usize::from(
                node.parent
                    .expect("a template node after the root has a parent"),
            );
            match parent {
                0 => tops.push(id),
                _ => self.arena.place("make_ordinary", made[parent], id, None),
            }
            made.push(id);
        }
        // the inserts rebuild the root's box, so the next layout drops
        // its kept node-free run: held again as a region
        // (`NestedBoxes::hold_guard_builds`) or gone as one (`keep_regions`)
        for top in tops {
            vapors_dom::Dom::insert_before(self, root, top, None);
        }
    }

    /// Ends `root`'s node-free state: its template, its record as the
    /// node-free state shared it (the instance keeps the one copy) and
    /// its reserved ids, which the caller fills.
    #[cfg(feature = "e712-node-free")]
    fn take_node_free(
        &mut self,
        root: NodeId,
    ) -> (
        &'static vapors_dom::instance::Template,
        std::rc::Rc<vapors_dom::instance::Record>,
        Box<[NodeId]>,
    ) {
        let element = self.arena.get_mut(root, "make_ordinary").element_mut();
        let instance = element.and_then(|e| e.instance.as_deref_mut());
        let instance =
            instance.expect("a node-free root holds its instance (Document::mount_instance)");
        let reserved: Box<[NodeId]> = instance.reserved().into();
        let free = instance.node_free();
        let free = free.expect("make_ordinary: a node-free root holds node-free values");
        let record = std::rc::Rc::clone(&free.record);
        instance.values = super::Values::Ordinary((*record).clone());
        instance.views = std::cell::OnceCell::new();
        let template = instance.template;
        let taken = (template, record, reserved);
        let element = self.arena.get_mut(root, "make_ordinary").element_mut();
        element.expect("checked above").region_hint = template.root().region_root;
        taken
    }
}
