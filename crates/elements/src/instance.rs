//! Instances (E712): a component the compiler emits as one shared
//! template and one record per instance (`vapors_dom::instance`) is
//! mounted here from the two. Its root element keeps the template and
//! the record. This first step builds the instance's subtree from them
//! at mount, node for node what the node-by-node code builds, with no
//! effect, owner or kept-dom clone: each value is fixed at mount.
//! `Document::set_instances(false)` makes every later mount build node
//! by node, so the two can be compared.

use vapors_dom::instance::{Create, Record, Template, TemplateElement, TemplateKind};
use vapors_dom::{Dom, NodeId};

use crate::document::Document;

/// An instance's root's share: the template it was mounted from and
/// its values.
pub(crate) struct Instance {
    pub(crate) template: &'static Template,
    pub(crate) record: Record,
}

/// Whether mounts take instances, and the node list they share.
pub(crate) struct Instances {
    pub(crate) on: bool,
    made: Vec<NodeId>,
}

impl Default for Instances {
    fn default() -> Self {
        Self {
            on: true,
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

    /// The root of a new instance of `template` holding `record`, not
    /// yet inserted, its subtree built from the two.
    pub(crate) fn mount_instance(&mut self, template: &'static Template, record: Record) -> NodeId {
        let mut made = std::mem::take(&mut self.instances.made);
        made.clear();
        for node in template.nodes {
            let id = match &node.kind {
                TemplateKind::Element(element) => self.template_element(element, &record),
                TemplateKind::Literal(text) => self.create_text(text),
                TemplateKind::Hole(slot) => self.create_text(record.text(*slot)),
            };
            if let Some(parent) = node.parent {
                self.append(made[usize::from(parent)], id);
            }
            made.push(id);
        }
        let root = made[0];
        self.instances.made = made;
        let element = self.arena.get_mut(root, "__mount_instance").element_mut();
        let element = element.expect("node 0 of a template is an element (Template::root)");
        element.instance = Some(Box::new(Instance { template, record }));
        root
    }

    /// One template element, created and hinted as the node-by-node code
    /// does, its bindings and toggles set from `record`.
    fn template_element(&mut self, element: &TemplateElement, record: &Record) -> NodeId {
        let node = match element.create {
            Create::Keyed => self.create_keyed_element(element.key),
            Create::FixedText => self.create_fixed_text_element(element.key),
            Create::BaselineRow => self.create_baseline_text_row(element.key),
        };
        if element.hover_fill {
            self.hint_hover_fill(node);
        }
        if element.region_root {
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
