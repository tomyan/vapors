//! The queries a node-free instance's descendants answer (E712 R2): an
//! id is a node's, a reserved descendant's, or refused as unknown or
//! stale (`Arena::slot_of`). A descendant answers from its instance's
//! template and record, as its node would in the node-by-node mount:
//! tag and key from the template, text from the literal or the record's
//! hole, attributes as the mount composes them (`instance_view.rs`),
//! parent and children by the template's parent links, its computed
//! style from the instance's styles.

use vapors_dom::instance::{TemplateKind, TemplateNode};
use vapors_dom::{NodeId, StyleKey};

use crate::document::Document;
use crate::dom_keyed::instance::Instance;
use crate::dom_keyed::instance::view::{ViewElement, view_elements};
use crate::keyed_texts::KeyedTexts;
use crate::node::Node;

/// What an id names.
pub(crate) enum Resolved<'a> {
    Node(&'a Node),
    Reserved(Descendant<'a>),
}

/// A node-free instance's descendant: its root, its template index and
/// the instance.
pub(crate) struct Descendant<'a> {
    pub(crate) root: NodeId,
    pub(crate) index: usize,
    pub(crate) instance: &'a Instance,
    /// The document's key texts, which its composed attributes share.
    pub(crate) texts: &'a KeyedTexts,
}

impl Document {
    /// What `id` names, or a panic naming `call` when it is unknown or
    /// stale. Only the node case is inlined: with no id reserved a read
    /// folds to the node lookup it made before reserved ids
    /// (`Arena::reserved_of`), and a reserved id takes `resolve_reserved`.
    #[inline]
    pub(crate) fn resolve(&self, id: NodeId, call: &str) -> Resolved<'_> {
        match self.arena.reserved_of(id, call) {
            None => Resolved::Node(self.arena.get(id, call)),
            Some((root, index)) => self.resolve_reserved(root, index, call),
        }
    }

    /// `node`'s property `name` (`Dom::current_property`). A compact
    /// row's member holds none: `set_property` makes its row ordinary
    /// first.
    pub(crate) fn property_of(
        &self,
        node: NodeId,
        name: &str,
    ) -> Option<&vapors_dom::PropertyValue> {
        match self.resolve(node, "current_property") {
            Resolved::Node(found) => found.element()?.properties.get(name),
            Resolved::Reserved(_) => None,
        }
    }

    /// [`Document::parent`] once an id is reserved.
    #[inline(never)]
    pub(crate) fn parent_resolved(&self, node: NodeId) -> Option<NodeId> {
        match self.resolve(node, "parent") {
            Resolved::Node(found) => found.parent,
            Resolved::Reserved(descendant) => Some(descendant.parent()),
        }
    }

    /// A reserved id's descendant: its root at slot `root`, its template
    /// index `index`.
    #[inline(never)]
    fn resolve_reserved(&self, root: u32, index: u16, call: &str) -> Resolved<'_> {
        let root = self.arena.id_at(root);
        let element = self.arena.get(root, call).element();
        let instance = element.and_then(|e| e.instance.as_deref());
        let instance =
            instance.expect("a reserved slot's root holds its instance (Document::mount_instance)");
        Resolved::Reserved(Descendant {
            root,
            index: usize::from(index),
            instance,
            texts: &self.keyed_texts,
        })
    }
}

impl Node {
    /// The node-free instance rooted at this node, if it is one.
    pub(crate) fn node_free_instance(&self) -> Option<&Instance> {
        let instance = self.element()?.instance.as_deref()?;
        instance.is_node_free().then_some(instance)
    }
}

impl<'a> Descendant<'a> {
    fn node(&self) -> &'a TemplateNode {
        &self.instance.template().nodes[self.index]
    }

    pub(crate) fn key(&self) -> Option<&'static StyleKey> {
        match &self.node().kind {
            TemplateKind::Element(element) => Some(element.key),
            TemplateKind::Literal(_) | TemplateKind::Hole(_) => None,
        }
    }

    pub(crate) fn tag(&self) -> Option<&'static str> {
        self.key().map(|key| key.tag)
    }

    pub(crate) fn text(&self) -> Option<&'a str> {
        match &self.node().kind {
            TemplateKind::Literal(text) => Some(text),
            TemplateKind::Hole(slot) => Some(self.instance.record().text(*slot)),
            TemplateKind::Element(_) => None,
        }
    }

    pub(crate) fn attribute(&self, name: &str) -> Option<&'a str> {
        self.instance
            .view(self.index, self.texts)?
            .attributes
            .get(name)
    }

    /// Its attributes in name order (`Attributes::iter`'s order).
    pub(crate) fn attributes(&self) -> Vec<(&'a str, &'a str)> {
        self.instance
            .view(self.index, self.texts)
            .map_or_else(Vec::new, |view| view.attributes.iter().collect())
    }

    pub(crate) fn parent(&self) -> NodeId {
        let parent = self
            .node()
            .parent
            .expect("a template node after the root has a parent");
        self.instance.id_of(self.root, usize::from(parent))
    }

    pub(crate) fn children(&self) -> Vec<NodeId> {
        self.instance.children_of(self.root, self.index)
    }

    pub(crate) fn computed(&self) -> Option<&'a vapors_css::cascade::ComputedStyle> {
        self.instance
            .styles()?
            .computed(self.index)
            .map(|style| &***style)
    }
}

impl Instance {
    /// The id of template node `index`: the root's, or a reserved one.
    pub(crate) fn id_of(&self, root: NodeId, index: usize) -> NodeId {
        if index == 0 {
            root
        } else {
            self.reserved()[index - 1]
        }
    }

    /// The template indices of `parent`'s children, in order.
    pub(crate) fn child_indices(&self, parent: u16) -> impl Iterator<Item = u16> + '_ {
        let count = u16::try_from(self.template().nodes.len()).expect("a template's nodes fit u16");
        (1..count)
            .filter(move |&index| self.template().nodes[usize::from(index)].parent == Some(parent))
    }

    /// The ids of template node `index`'s children, in order.
    pub(crate) fn children_of(&self, root: NodeId, index: usize) -> Vec<NodeId> {
        let parent = Some(u16::try_from(index).expect("a template of fewer than 2^16 nodes"));
        (self.template().nodes.iter().enumerate())
            .filter(|(_, node)| node.parent == parent)
            .map(|(at, _)| self.id_of(root, at))
            .collect()
    }

    /// The ids of the template's elements after the root, in template
    /// order (the template lists its nodes in document order).
    pub(crate) fn element_ids(&self, root: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        (self.template().nodes.iter().enumerate().skip(1))
            .filter(|(_, node)| matches!(node.kind, TemplateKind::Element(_)))
            .map(move |(at, _)| self.id_of(root, at))
    }

    /// Template element `index`'s attributes as its node would hold them.
    fn view(&self, index: usize, texts: &KeyedTexts) -> Option<&ViewElement> {
        let views = self.views.get_or_init(|| {
            let keyed = |key| texts.compact_shared(key);
            view_elements(self.template(), self.record(), keyed).unwrap_or_else(|refusal| {
                panic!("a mounted node-free instance's attributes refuse ({refusal}): its mount composed them")
            })
        });
        views[index].as_ref()
    }
}
