//! A node-free instance made ordinary in place (E712 R4): a mutating
//! call that names one of its descendants, or changes its root's
//! children, first builds the descendants as the ordinary mount builds
//! them, each in its reserved slot so its id does not change, and
//! inserts them under the root through the ordinary attached path,
//! which marks what they restyle and rebuild. The row stays ordinary
//! from then on.

use vapors_dom::{NodeId, StyleKey};

use crate::document::Document;
use crate::dom_impl::insert_marked::InsertMarks;
use crate::dom_keyed::instance::select::RefusedRoot;
use crate::node::{Element, Kind, Node};
use seed::Seed;

impl Document {
    // The ordinary mount and the materialise each have their own
    // creators, constructors, attribute lookups and copies, so the
    // mount's callees keep it as their one caller and are inlined there
    // as before the compact path was compiled in (show microbench: about
    // +0.6M instructions when shared, +0.47M while only the creators were
    // split). `instance_creators_tests.rs` holds the two creators' elements
    // alike.

    /// Creates a keyed element as `create_keyed_element` does.
    pub(crate) fn create_keyed(&mut self, key: &'static StyleKey) -> NodeId {
        let attributes = self.keyed_texts.of(key);
        let node = self
            .arena
            .insert(Node::new(Kind::Element(Element::keyed(key, attributes))));
        if let Some(refusal) = self.sheets.keyed_refusal(key) {
            self.refuse(node, format!("create_keyed_element: {refusal}"));
        }
        node
    }

    /// [`Document::create_keyed`] in the reserved slot `at`, its id kept.
    pub(crate) fn create_keyed_in(&mut self, key: &'static StyleKey, at: NodeId) -> NodeId {
        let attributes = self.keyed_texts.compact_of(key);
        let element = Element::keyed_compact(key, attributes);
        self.arena.fill(at, Node::new(Kind::Element(element)));
        if let Some(refusal) = self.sheets.keyed_refusal(key) {
            self.refuse(at, format!("create_keyed_element: {refusal}"));
        }
        at
    }

    /// A new text node.
    pub(crate) fn create_text(&mut self, text: &str) -> NodeId {
        self.arena.insert(Node::new(Kind::Text(text.to_owned())))
    }

    /// A text node in the reserved slot `at`, its id kept.
    pub(crate) fn create_text_in(&mut self, text: &str, at: NodeId) -> NodeId {
        self.arena.fill(at, Node::new(Kind::Text(text.to_owned())));
        at
    }

    /// Makes the node-free instance `node` belongs to ordinary when
    /// `node` is one of its descendants; any other node is left as it is.
    /// An unknown or stale `node` panics naming `call`.
    pub(crate) fn make_ordinary_for(&mut self, node: NodeId, call: &str) {
        if !self.compact_mounted() {
            return;
        }
        // `reserved_of` skips the check while no id is reserved, and the
        // mutation's own reads would then name another call
        if !self.arena.any_reserved() {
            let _ = self.arena.get(node, call);
            return;
        }
        if let Some((root, _)) = self.arena.reserved_of(node, call) {
            let root = self.arena.id_at(root);
            self.materialise_for_mutation(root, Seed::FromInstance);
        }
    }

    /// `insert_before`'s ids: a node-free `parent` gains a child, so it
    /// is made ordinary as a descendant named by any of the three is.
    pub(crate) fn make_ordinary_around(
        &mut self,
        parent: NodeId,
        child: NodeId,
        before: Option<NodeId>,
    ) {
        if !self.compact_mounted() {
            return;
        }
        for node in [Some(parent), Some(child), before].into_iter().flatten() {
            self.make_ordinary_for(node, "insert_before");
        }
        // a reserved parent is a node now; seeded as for any mutation:
        // the child's own insert, after, marks what it restyles
        if self.is_node_free(parent) {
            self.materialise_for_mutation(parent, Seed::FromInstance);
        }
        if self.ax.owner.none().is_err() && self.attached(parent) {
            self.make_inserted_ordinary(child);
        }
    }

    /// While an accessibility mirror is attached, a subtree joining the
    /// document holds no compact row: one mounted outside it before the
    /// attach (which made only the document's rows ordinary) is made
    /// ordinary here, before the insert is placed and recorded. Walks
    /// `top`'s subtree alone.
    fn make_inserted_ordinary(&mut self, top: NodeId) {
        let roots: Vec<NodeId> = (self.arena.each_element_under(top))
            .filter(|&node| self.is_node_free(node))
            .collect();
        // not seeded: the mirror's refusal is the whole document's, and
        // its rows restyle as inserted nodes
        for root in roots {
            self.materialise_for_mutation(root, Seed::No);
        }
    }

    /// Makes every node-free instance in the document ordinary, for the
    /// accessibility mirror: not seeded, as `make_inserted_ordinary`.
    pub(crate) fn make_every_instance_ordinary(&mut self) {
        for root in self.compact_root_ids() {
            self.materialise_for_mutation(root, Seed::No);
        }
    }

    /// [`Document::make_ordinary`] for a mutation or the accessibility
    /// mirror, counted.
    fn materialise_for_mutation(&mut self, root: NodeId, seed: Seed) {
        self.instances.compact.counts.materialised_by_mutation += 1;
        self.make_ordinary(root, seed);
    }

    /// [`Document::make_ordinary`] for a root layout refused after the
    /// style pass admitted it (`update_late.rs`), counted.
    pub(crate) fn materialise_late(&mut self, root: NodeId) {
        self.instances.compact.counts.late_refusals += 1;
        // not seeded: the refusal said its styles are not to be relied on
        self.make_ordinary(root, Seed::No);
    }

    /// [`Document::make_ordinary`] for a root the style pass refused,
    /// counted at its first restyle or as an invalidation after
    /// (`restyle_refused.rs`).
    pub(crate) fn materialise_refused(&mut self, refused: RefusedRoot) {
        let counts = &mut self.instances.compact.counts;
        if refused.later {
            counts.invalidated += 1;
        } else {
            counts.refused_style += 1;
        }
        // not seeded: its round restyles the subtree (`restyle_refused.rs`)
        self.make_ordinary(refused.root, Seed::No);
    }

    /// Builds the descendants of the node-free instance at `root` in
    /// their reserved slots and inserts them; `take_node_free` clears
    /// the styles and views the node-free path kept.
    fn make_ordinary(&mut self, root: NodeId, seed: Seed) {
        let NodeFreeTaken {
            template,
            record,
            reserved,
            stored,
            styles,
        } = self.take_node_free(root);
        assert_eq!(
            reserved.len(),
            template.nodes.len() - 1,
            "make_ordinary: {root:?} holds a reserved id for each template node after the root (Document::reserve_descendants)"
        );
        // decided before the build, whose bound writes mark as it says
        let marks = self.seed_marks((root, template), &styles, seed);
        let mut made = Vec::with_capacity(template.nodes.len());
        made.push(root);
        let mut tops = Vec::new();
        for (node, &at) in template.nodes[1..].iter().zip(reserved.iter()) {
            let id = self.template_node(&node.kind, &record, Some(at), marks);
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
        #[cfg(debug_assertions)]
        self.check_rebuilt_refusals(root, &made[1..], &stored);
        #[cfg(not(debug_assertions))]
        let _ = stored;
        if marks == InsertMarks::Seeded {
            self.seed_built((root, template, &made[1..]), &styles);
        }
        // the inserts rebuild the root's box, so the next layout drops
        // its kept node-free run: held again as a region
        // (`NestedBoxes::hold_guard_builds`) or gone as one (`keep_regions`)
        for top in tops {
            self.insert_marked(root, top, None, marks);
        }
        self.reapply_pointer_flags(&made[1..]);
    }

    /// Ends `root`'s node-free state: its template, its record as the
    /// node-free state shared it (the instance keeps the one copy) and
    /// its reserved ids, which the caller fills.
    fn take_node_free(&mut self, root: NodeId) -> NodeFreeTaken {
        let element = self.arena.get_mut(root, "make_ordinary").element_mut();
        let instance = element.and_then(|e| e.instance.as_deref_mut());
        let instance =
            instance.expect("a node-free root holds its instance (Document::mount_instance)");
        let reserved: Box<[NodeId]> = instance.reserved().into();
        let free = instance.end_node_free(root, &mut self.instances.writes);
        let free = free.expect("make_ordinary: a node-free root holds node-free values");
        let record = std::rc::Rc::clone(free.record_rc());
        let styles = std::rc::Rc::clone(free.styles_rc());
        let stored = free.member_refused;
        let template = instance.template();
        let taken = NodeFreeTaken {
            template,
            record,
            reserved,
            stored,
            styles,
        };
        let element = self.arena.get_mut(root, "make_ordinary").element_mut();
        element.expect("checked above").region_hint = template.root().region_root;
        taken
    }
}

#[cfg(debug_assertions)]
#[path = "instance_materialise_check.rs"]
mod check;

#[path = "instance_seed.rs"]
mod seed;

#[cfg(test)]
#[path = "instance_creators_tests.rs"]
mod creators_tests;

/// What a node-free root held, taken as it becomes ordinary.
struct NodeFreeTaken {
    template: &'static vapors_dom::instance::Template,
    record: std::rc::Rc<vapors_dom::instance::Record>,
    /// Its reserved ids, which the caller fills.
    reserved: Box<[NodeId]>,
    /// Its members' refusals as the compact mount kept them.
    stored: Box<[String]>,
    /// Its members' styles as its last restyle left them, for the seed
    /// (`instance_seed.rs`).
    styles: std::rc::Rc<crate::dom_keyed::instance::InstanceStyles>,
}
