//! Instances (E712): a component the compiler emits as one shared
//! template and one record per instance (`vapors_dom::instance`) is
//! mounted here from the two. Its root element keeps the template and
//! the record. This first step builds the instance's subtree from them
//! at mount, node for node what the node-by-node code builds, with no
//! effect, owner or kept-dom clone: each value is fixed at mount.
//! `Document::set_instances(false)` makes every later mount build node
//! by node, so the two can be compared.

use std::rc::Rc;
use vapors_dom::instance::{Create, Record, Template, TemplateElement, TemplateKind};

use vapors_dom::{Dom, NodeId};

use crate::style::{Counted, Used};

use crate::document::Document;

/// An instance's root's share: the template it was mounted from and
/// its values.
pub(crate) struct Instance {
    pub(crate) template: &'static Template,
    pub(crate) record: Record,
    /// Whether its descendants have no node (the E712 proof mode).
    pub(crate) node_free: bool,
    /// Its template elements' styles, when node-free
    /// (`instance_restyle.rs`).
    pub(crate) styles: InstanceStyles,
    /// When node-free, the reserved id of each template node after the
    /// root, in template order (`Arena::reserve`); freed with the root.
    pub(crate) reserved: Box<[NodeId]>,
    /// Its template elements' attributes as their nodes would hold them,
    /// composed at the first query (`instance_queries.rs`): the record
    /// does not change after mount.
    pub(crate) views: std::cell::OnceCell<Vec<Option<crate::instance_view::ViewElement>>>,
}

/// A node-free instance's template elements' computed and used styles,
/// by template index; `None` for a text node.
#[derive(Clone, Default)]
pub(crate) struct InstanceStyles {
    computed: Vec<Option<Rc<Counted>>>,
    used: Vec<Option<Rc<Used>>>,
}

impl InstanceStyles {
    pub(crate) fn sized(nodes: usize) -> Self {
        Self {
            computed: vec![None; nodes],
            used: vec![None; nodes],
        }
    }

    pub(crate) fn set(&mut self, index: usize, computed: Rc<Counted>, used: Rc<Used>) {
        self.computed[index] = Some(computed);
        self.used[index] = Some(used);
    }

    /// The styles of the template element at `index`, a parent.
    pub(crate) fn parent(&self, index: usize) -> (Option<Rc<Counted>>, Option<Rc<Used>>) {
        (self.computed[index].clone(), self.used[index].clone())
    }

    /// The computed style of the template element at `index`.
    pub(crate) fn computed(&self, index: usize) -> Option<&Rc<Counted>> {
        self.computed.get(index)?.as_ref()
    }

    /// The used style of the template element at `index`.
    pub(crate) fn used(&self, index: usize) -> Option<&Rc<Used>> {
        self.used.get(index)?.as_ref()
    }
}

/// Whether mounts take instances, and the node list they share.
pub(crate) struct Instances {
    pub(crate) on: bool,
    /// The proof mode: roots alone (`set_node_free_proof`).
    node_free: bool,
    made: Vec<NodeId>,
}

impl Default for Instances {
    fn default() -> Self {
        Self {
            on: true,
            node_free: false,
            made: Vec::new(),
        }
    }
}

impl Document {
    /// Whether components that compile to a template mount as instances
    /// (the default) or node by node, as every component did before.
    #[doc(hidden)]
    pub fn set_instances(&mut self, on: bool) {
        self.instances.on = on;
    }

    /// The E712 proof mode: each later instance mounts its root alone,
    /// its descendants with no node, unpainted and unlaid. Local
    /// measurement only; off by default. A query that would reach the
    /// descendants panics naming itself and the root
    /// (`refuse_node_free`).
    #[cfg(feature = "e712-node-free")]
    #[doc(hidden)]
    pub fn set_node_free_proof(&mut self, on: bool) {
        self.instances.node_free = on;
    }

    /// The live roots of node-free instances (the proof mode's rows).
    #[cfg(feature = "e712-node-free")]
    #[doc(hidden)]
    #[must_use]
    pub fn node_free_roots(&self) -> usize {
        let elements = crate::check::elements(&self.arena, self.body());
        elements
            .into_iter()
            .filter(|&node| self.is_node_free(node))
            .count()
    }

    /// The layout runs a template row's program answered since the last
    /// call (`layout/tree_row_program.rs`).
    #[cfg(feature = "e712-node-free")]
    #[doc(hidden)]
    #[must_use]
    pub fn e712_program_runs_taken() -> usize {
        PROGRAM_RUNS.with(|runs| runs.replace(0))
    }

    /// The kinds of ask the region evaluator met since the last call,
    /// counted (the proof mode's diagnosis).
    #[cfg(feature = "e712-node-free")]
    #[doc(hidden)]
    #[must_use]
    pub fn e712_asks_taken() -> Vec<(String, usize)> {
        crate::layout::region::nested::PASS.with(|pass| pass.set(0));
        let asks = crate::layout::region::nested::ASKS
            .with(|asks| std::mem::take(&mut *asks.borrow_mut()));
        asks.into_iter().collect()
    }

    /// The reserved ids held now (E712 R1).
    #[cfg(feature = "e712-node-free")]
    #[doc(hidden)]
    #[must_use]
    pub fn reserved_slots(&self) -> usize {
        self.arena.reserved()
    }

    /// The reserved ids of the node-free instance rooted at `root`.
    #[cfg(feature = "e712-node-free")]
    #[doc(hidden)]
    #[must_use]
    pub fn reserved_ids(&self, root: NodeId) -> Vec<NodeId> {
        self.arena.get(root, "reserved_ids").reserved_ids().to_vec()
    }

    /// The bytes of one arena slot, and the slots in use and allocated.
    #[cfg(feature = "e712-node-free")]
    #[doc(hidden)]
    #[must_use]
    pub fn slot_bytes(&self) -> (usize, usize, usize) {
        self.arena.slot_bytes()
    }

    /// The nodes in the document, counted without walking it.
    #[cfg(feature = "e712-node-free")]
    #[doc(hidden)]
    #[must_use]
    pub fn live_nodes(&self) -> usize {
        self.arena.live()
    }

    /// The used style of template element `index` of the node-free
    /// instance rooted at `root`, as `Debug` shows it; `None` before it
    /// is styled or for a text node (the proof's tests).
    #[cfg(feature = "e712-node-free")]
    #[doc(hidden)]
    #[must_use]
    pub fn instance_used_debug(&self, root: NodeId, index: usize) -> Option<String> {
        let element = self.arena.get(root, "instance_used_debug").element()?;
        let used = element.instance.as_ref()?.styles.used(index)?;
        Some(format!("{used:?}"))
    }

    /// The used style of `node` as `Debug` shows it (the proof's tests).
    #[cfg(feature = "e712-node-free")]
    #[doc(hidden)]
    #[must_use]
    pub fn used_debug(&self, node: NodeId) -> Option<String> {
        let used = self.kept.as_ref()?.used.get(&node)?;
        Some(format!("{used:?}"))
    }

    /// The node-free roots in document order (the proof's tests).
    #[cfg(feature = "e712-node-free")]
    #[doc(hidden)]
    #[must_use]
    pub fn node_free_root_ids(&self) -> Vec<NodeId> {
        let elements = crate::check::elements(&self.arena, self.body());
        elements
            .into_iter()
            .filter(|&node| self.is_node_free(node))
            .collect()
    }

    /// A reserved id for each of `template`'s nodes after the root of the
    /// node-free instance at `root`, in template order.
    fn reserve_descendants(&mut self, root: NodeId, template: &Template) -> Box<[NodeId]> {
        (1..template.nodes.len())
            .map(|index| {
                let index = u16::try_from(index).expect("a template of fewer than 2^16 nodes");
                self.arena.reserve(root, index)
            })
            .collect()
    }

    /// The first node-free root in document order, walked from the arena
    /// links (the refusals' search, E716 review P2).
    pub(crate) fn first_node_free_root(&self) -> Option<NodeId> {
        let elements = crate::check::elements(&self.arena, self.body());
        elements.into_iter().find(|&node| self.is_node_free(node))
    }

    /// Whether `node` is the root of a node-free instance.
    pub(crate) fn is_node_free(&self, node: NodeId) -> bool {
        let element = self.arena.get(node, "is_node_free").element();
        element
            .and_then(|e| e.instance.as_ref())
            .is_some_and(|i| i.node_free)
    }

    /// Panics when `node` is a node-free root: `query` would answer for
    /// descendants that have no node (E712-D1: loud, never empty).
    pub(crate) fn refuse_node_free(&self, query: &str, node: NodeId) {
        assert!(
            !self.is_node_free(node),
            "Document::{query} reached {node:?}, the root of a node-free instance (E712 proof mode): \
             its descendants have no node, so the query has no answer; run without the e712-node-free \
             proof mode (Document::set_node_free_proof(false))"
        );
    }

    /// The root of a new instance of `template` holding `record`, not
    /// yet inserted, its subtree built from the two.
    pub(crate) fn mount_instance(&mut self, template: &'static Template, record: Record) -> NodeId {
        if self.instances.node_free {
            // a node-free root stands as a region, its members the
            // template's boxes (layout/boxes_instance.rs)
            let root = self.template_element(template.root(), &record, false, None);
            assert!(
                self.ax.owner.none().is_ok(),
                "Document::mount_instance made {root:?}, the root of a node-free instance (E712 proof mode), \
                 while an accessibility mirror is attached: the mirror would pass over its descendants, which \
                 have no node; detach it or run without the proof mode"
            );
            self.__hint_region_root(root);
            let reserved = self.reserve_descendants(root, template);
            self.attach(
                root,
                Instance {
                    template,
                    record,
                    node_free: true,
                    styles: InstanceStyles::default(),
                    reserved,
                    views: std::cell::OnceCell::new(),
                },
            );
            return root;
        }
        let mut made = std::mem::take(&mut self.instances.made);
        made.clear();
        for node in template.nodes {
            let id = self.template_node(&node.kind, &record, None);
            if let Some(parent) = node.parent {
                self.append(made[usize::from(parent)], id);
            }
            made.push(id);
        }
        let root = made[0];
        self.instances.made = made;
        self.attach(
            root,
            Instance {
                template,
                record,
                node_free: false,
                styles: InstanceStyles::default(),
                reserved: Box::default(),
                views: std::cell::OnceCell::new(),
            },
        );
        root
    }

    /// One template node built as the ordinary mount builds it, in the
    /// reserved slot `at` when given (`instance_materialise.rs`).
    pub(crate) fn template_node(
        &mut self,
        kind: &TemplateKind,
        record: &Record,
        at: Option<NodeId>,
    ) -> NodeId {
        match kind {
            TemplateKind::Element(element) => self.template_element(element, record, true, at),
            TemplateKind::Literal(text) => self.create_text_at(text, at),
            TemplateKind::Hole(slot) => self.create_text_at(record.text(*slot), at),
        }
    }

    fn attach(&mut self, root: NodeId, instance: Instance) {
        let element = self.arena.get_mut(root, "__mount_instance").element_mut();
        let element = element.expect("node 0 of a template is an element (Template::root)");
        element.instance = Some(Box::new(instance));
    }

    /// One template element, created and hinted as the node-by-node code
    /// does, its bindings and toggles set from `record`.
    /// `regions` is off for a node-free root: a region of no members is
    /// not one (the proof mode only). `at` is a reserved slot to build it
    /// in (`instance_materialise.rs`).
    fn template_element(
        &mut self,
        element: &TemplateElement,
        record: &Record,
        regions: bool,
        at: Option<NodeId>,
    ) -> NodeId {
        let node = self.create_keyed_at(element.key, at);
        let made = self.arena.get_mut(node, "template_element").element_mut();
        let made = made.expect("created element");
        made.fixed_text_site = matches!(element.create, Create::FixedText);
        made.baseline_row_site = matches!(element.create, Create::BaselineRow);
        if element.hover_fill {
            self.hint_hover_fill(node);
        }
        if element.region_root && regions {
            self.__hint_region_root(node);
        }
        for &(property, slot) in element.bound {
            self.bind_style(node, property, record.bound(slot));
        }
        if !element.toggles.is_empty() {
            let toggles: Vec<(&str, bool)> = (element.toggles.iter())
                .map(|&(class, slot)| (class, record.toggle(slot)))
                .collect();
            self.toggle_classes(node, &toggles);
        }
        node
    }
}

#[cfg(feature = "e712-node-free")]
thread_local! {
    /// Layout runs the program answered since last taken (the proof
    /// mode's check, `Document::e712_program_runs_taken`), counted by
    /// `layout/tree_row_program.rs`.
    pub(crate) static PROGRAM_RUNS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
