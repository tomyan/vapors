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

use crate::document::Document;

/// An instance's root's share: the template it was mounted from and
/// its values.
pub(crate) struct Instance {
    pub(crate) template: &'static Template,
    /// Its values: the record, and when node-free its styles and
    /// reserved ids (`instance_values.rs`).
    pub(crate) values: Values,
    /// Its template elements' attributes as their nodes would hold them,
    /// composed at the first query (`instance_queries.rs`): the record
    /// does not change after mount.
    pub(crate) views:
        std::cell::OnceCell<Vec<Option<crate::dom_keyed::instance::view::ViewElement>>>,
}

#[path = "instance_styles.rs"]
mod styles;
pub(crate) use styles::InstanceStyles;
#[path = "instance_values.rs"]
mod values;
pub(crate) use values::{NodeFree, Values};

/// Whether mounts take instances, and the node list they share.
pub(crate) struct Instances {
    pub(crate) on: bool,
    /// The proof mode: roots alone (`set_node_free_proof`).
    node_free: bool,
    /// Set by the first compact mount and never cleared: until then no
    /// root is compact, so the mutation and restyle paths skip their
    /// compact lookups, as the builds without the machinery did.
    compact_mounted: bool,
    made: Vec<NodeId>,
}

impl Default for Instances {
    fn default() -> Self {
        Self {
            on: true,
            node_free: false,
            compact_mounted: false,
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
    /// measurement only; off by default. Queries answer the descendants
    /// from the template and the record (`instance_queries.rs`); a
    /// mutation naming one, or attaching the accessibility mirror, makes
    /// the instance ordinary in place (`instance_materialise.rs`), and a
    /// mount while the mirror is attached builds node by node.
    #[cfg(feature = "e712-node-free")]
    #[doc(hidden)]
    pub fn set_node_free_proof(&mut self, on: bool) {
        self.instances.node_free = on;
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

    /// Keeps on `root` the refusal of each template element's key below
    /// it, as a node made from a key keeps its own (`node.rs` `keyed`):
    /// the style probe trusts a key's shape.
    fn refuse_member_shapes(&mut self, root: NodeId, template: &Template) {
        for node in template.nodes.iter().skip(1) {
            let TemplateKind::Element(made) = &node.kind else {
                continue;
            };
            if let Some(why) = made.key.shape_refusal() {
                self.refuse(root, format!("mount_instance: {why}"));
            }
        }
    }

    /// Whether any instance has mounted compact in this document.
    pub(crate) fn compact_mounted(&self) -> bool {
        self.instances.compact_mounted
    }

    /// Whether `node` is the root of a node-free instance.
    pub(crate) fn is_node_free(&self, node: NodeId) -> bool {
        if !self.compact_mounted() {
            return false;
        }
        let element = self.arena.get(node, "is_node_free").element();
        element
            .and_then(|e| e.instance.as_ref())
            .is_some_and(|i| i.is_node_free())
    }

    /// The node-free roots in document order.
    pub(crate) fn compact_root_ids(&self) -> Vec<NodeId> {
        let elements = crate::check::elements(&self.arena, self.body());
        elements
            .into_iter()
            .filter(|&node| self.is_node_free(node))
            .collect()
    }

    /// The root of a new instance of `template` holding `record`, not
    /// yet inserted, its subtree built from the two.
    pub(crate) fn mount_instance(&mut self, template: &'static Template, record: Record) -> NodeId {
        // an attached accessibility mirror reads descendants as nodes
        if self.instances.node_free && self.ax.owner.none().is_ok() {
            // a node-free root stands as a region, its members the
            // template's boxes (layout/boxes_instance.rs)
            let root = self.template_element(template.root(), &record, false, None);
            (self.arena.get_mut(root, "mount_instance").element_mut())
                .expect("a template's root is an element")
                .region_hint = true;
            self.instances.compact_mounted = true;
            let reserved = self.reserve_descendants(root, template);
            self.refuse_member_shapes(root, template);
            self.attach(
                root,
                Instance {
                    template,
                    values: Values::NodeFree(NodeFree {
                        record: Rc::new(record),
                        styles: Rc::default(),
                        reserved: reserved.into(),
                    }),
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
                values: Values::Ordinary(record),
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
            TemplateKind::Literal(text) => self.text_at(text, at),
            TemplateKind::Hole(slot) => self.text_at(record.text(*slot), at),
        }
    }

    fn text_at(&mut self, text: &str, at: Option<NodeId>) -> NodeId {
        match at {
            None => self.create_text(text),
            Some(at) => self.create_text_in(text, at),
        }
    }

    fn attach(&mut self, root: NodeId, instance: Instance) {
        let element = self.arena.get_mut(root, "mount_instance").element_mut();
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
        let node = match at {
            None => self.create_keyed(element.key),
            Some(at) => self.create_keyed_in(element.key, at),
        };
        let made = self.arena.get_mut(node, "template_element").element_mut();
        let made = made.expect("created element");
        made.fixed_text_site = matches!(element.create, Create::FixedText);
        made.baseline_row_site = matches!(element.create, Create::BaselineRow);
        // the region hint generated code sets on the node it names
        made.region_hint = element.region_root && regions;
        if element.hover_fill {
            self.hint_hover_fill(node);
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
#[path = "instance_probe.rs"]
mod probe;
#[cfg(feature = "e712-diag")]
pub(crate) use probe::{ELEMENTS_SHARED, ELEMENTS_STYLED, PROGRAM_RUNS};

#[path = "instance_materialise.rs"]
mod materialise;
#[path = "instance_queries.rs"]
pub(crate) mod queries;
#[path = "instance_restyle.rs"]
pub(crate) mod restyle;
#[path = "instance_restyle_share.rs"]
mod restyle_share;
#[path = "instance_row.rs"]
pub(crate) mod row;
#[path = "instance_view.rs"]
pub(crate) mod view;

#[cfg(test)]
#[path = "instance_select_tests.rs"]
mod select_tests;

#[cfg(all(test, feature = "e712-node-free"))]
#[path = "instance_test_page.rs"]
mod test_page;

#[cfg(all(test, feature = "e712-node-free"))]
#[path = "instance_materialise_paint_tests.rs"]
mod materialise_paint_tests;

#[cfg(all(test, feature = "e712-diag"))]
#[path = "instance_shared_page.rs"]
mod shared_page;

#[cfg(all(test, feature = "e712-diag"))]
#[path = "instance_shared_refusal_tests.rs"]
mod shared_refusal_tests;

#[cfg(all(test, feature = "e712-node-free"))]
#[path = "instance_style_tests.rs"]
mod style_tests;

#[cfg(all(test, feature = "e712-node-free"))]
#[path = "instance_rows_tests.rs"]
mod rows_tests;

#[cfg(all(test, feature = "e712-node-free"))]
#[path = "instance_focus_tests.rs"]
mod focus_tests;

#[cfg(all(test, feature = "e712-node-free"))]
#[path = "instance_state_tests.rs"]
mod state_tests;

#[cfg(all(test, feature = "e712-node-free"))]
#[path = "instance_risk_tests.rs"]
mod risk_tests;
