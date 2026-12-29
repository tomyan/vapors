//! A node-free instance in a deferred row's record (E712): the row
//! itself, or an instance under it. The record holds the instance's
//! template and its shared values, the record of texts, the styles and
//! the reserved ids, and no copy of a member: the members are made only
//! when a reader asks (`RowRecord::laid_out`, `RowRecord::elements`).
//! Each pass checks that the values are still the instance's, by its
//! root's id (generation included) and by pointer
//! (`Rows::check_instances`, which refuses an unmarked mismatch): a
//! restyle replaces the styles whole, a materialisation ends the
//! node-free state, and a removal frees the root, so a record of any of
//! them is no longer current.

use std::rc::Rc;

use rustc_hash::FxHashMap;
use vapors_dom::NodeId;
use vapors_dom::instance::{Record, Template, TemplateKind};

use crate::arena::Arena;
use crate::dom_keyed::instance::{Instance, InstanceStyles};
use crate::node::{Element, Kind, Node};
use crate::style::UsedMap;

/// What a deferred row's record holds of one node-free instance.
pub(super) struct Shared {
    root: NodeId,
    template: &'static Template,
    record: Rc<Record>,
    styles: Rc<InstanceStyles>,
    reserved: Rc<[NodeId]>,
}

impl Shared {
    /// `instance`'s values, rooted at `root`.
    pub(super) fn of(root: NodeId, instance: &Instance) -> Self {
        let values = (instance.node_free())
            .expect("Shared::of: a node-free instance (RowRecord::of takes no other)");
        Self {
            root,
            template: instance.template,
            record: Rc::clone(&values.record),
            styles: Rc::clone(&values.styles),
            reserved: Rc::clone(&values.reserved),
        }
    }

    /// The root, which the document marks when it changes the instance.
    pub(super) fn root(&self) -> NodeId {
        self.root
    }

    /// What of these values `arena`'s instance at `root` no longer has,
    /// when its root is still held; `None` when all are its own.
    pub(super) fn mismatch(&self, arena: &Arena) -> Option<&'static str> {
        let found = arena.get(self.root, "row_record");
        let Some(instance) = found.node_free_instance() else {
            return Some("the instance is no longer node-free");
        };
        if !std::ptr::eq(instance.template, self.template) {
            return Some("another template");
        }
        let Some(values) = instance.node_free() else {
            return Some("the instance is no longer node-free");
        };
        if !Rc::ptr_eq(&values.record, &self.record) {
            return Some("another record");
        }
        if !Rc::ptr_eq(&values.styles, &self.styles) {
            return Some("other styles");
        }
        (!Rc::ptr_eq(&values.reserved, &self.reserved)).then_some("other reserved ids")
    }

    /// The members that are elements, by reserved id, in template order.
    pub(super) fn elements(&self) -> impl Iterator<Item = NodeId> + '_ {
        let nodes = self.template.nodes.iter().enumerate().skip(1);
        nodes
            .filter(|(_, node)| matches!(node.kind, TemplateKind::Element(_)))
            .map(|(index, _)| self.reserved[index - 1])
    }

    /// Makes the members under `parent` in a record's own `arena`, as the
    /// node-by-node mount makes them, each element's style its
    /// template style and its name its reserved id in `names`.
    pub(super) fn add(
        &self,
        (arena, used): (&mut Arena, &mut UsedMap),
        names: &mut FxHashMap<NodeId, (NodeId, bool)>,
        parent: NodeId,
        append: fn(&mut Arena, NodeId, NodeId),
    ) {
        let mut made = Vec::with_capacity(self.template.nodes.len());
        made.push(parent);
        for (index, node) in self.template.nodes.iter().enumerate().skip(1) {
            let kind = match &node.kind {
                TemplateKind::Literal(text) => Kind::Text((*text).to_string()),
                TemplateKind::Hole(slot) => Kind::Text(self.record.text(*slot).to_string()),
                TemplateKind::Element(element) => Kind::Element(Element::new(element.key.tag)),
            };
            let is_element = matches!(kind, Kind::Element(_));
            let made_node = arena.insert(Node::new(kind));
            if is_element {
                let style = self.styles.used(index).unwrap_or_else(|| {
                    panic!(
                        "a deferred row's node-free member {index} of {} has no used style: a record is current \
                         only while its instance's styles are the ones it holds (Rows::check_instances)",
                        self.template.site
                    )
                });
                used.insert(made_node, Rc::clone(style));
                names.insert(made_node, (self.reserved[index - 1], style.visible));
            }
            let parent = node
                .parent
                .expect("a template node after the root has a parent");
            append(arena, made[usize::from(parent)], made_node);
            made.push(made_node);
        }
    }
}
