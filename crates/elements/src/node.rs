//! A node of the element tree: an element or a text run, and its links
//! to parent and siblings.

use std::borrow::Cow;
use std::collections::BTreeMap;

use crate::attributes::Attributes;

use vapors_css::tree::States;
use vapors_dom::{NodeId, PropertyValue, StyleKey};

/// What a node is.
pub(crate) enum Kind {
    /// An element with its tag, attributes, properties and listeners.
    Element(Element),
    /// A text node.
    Text(String),
}

/// An element's own data.
pub(crate) struct Element {
    /// The key's own text for a keyed element, else the text it was
    /// created with.
    pub(crate) tag: Cow<'static, str>,
    pub(crate) attributes: Attributes,
    pub(crate) properties: BTreeMap<String, PropertyValue>,
    /// Shared so dispatch can call them with the document unborrowed.
    pub(crate) listeners: Vec<(String, vapors_dom::Listener)>,
    /// The pointer's flags: `:hover` and `:active`.
    pub(crate) states: States,
    /// The template's key, for an element `create_keyed_element` made.
    pub(crate) key: Option<&'static StyleKey>,
    /// Which of the key's `class:` directives are on, as bits.
    pub(crate) toggles: u64,
    pub(crate) fixed_text_site: bool,
    pub(crate) baseline_row_site: bool,
    /// The compiler marked this element a region root (`Dom::__hint_region_root`).
    pub(crate) region_hint: bool,
    /// The calls refused on it, each naming the site and the fix
    /// (`dom_keyed`); every update refuses while it is in the tree.
    pub(crate) refused: Vec<String>,
    /// The declarations `style:` bindings made, in property order: the
    /// element's own slots, read as inline style (`bound_style`).
    pub(crate) bound: Vec<(vapors_dom::BoundProperty, String)>,
    /// The template and record of the instance this element is the root
    /// of (`instance.rs`). Written only by the mount's `attach`, on a root
    /// that holds none, and by the restyle putting back the instance it
    /// took (`instance_restyle.rs`); each asserts the slot is empty in
    /// debug builds. A deferred row's record compares the instance's
    /// values (`layout/row_defer_written.rs`), and only the writes
    /// `instance_values.rs` names are recorded for that check: any other
    /// write here, a swap or a `None`, would change them unseen.
    pub(crate) instance: Option<Box<crate::dom_keyed::instance::Instance>>,
}

impl Element {
    pub(crate) fn new(tag: &str) -> Self {
        Self::tagged(Cow::Owned(tag.to_owned()))
    }

    fn tagged(tag: Cow<'static, str>) -> Self {
        Self {
            tag,
            attributes: Attributes::default(),
            properties: BTreeMap::new(),
            listeners: Vec::new(),
            states: States::NONE,
            key: None,
            toggles: 0,
            fixed_text_site: false,
            baseline_row_site: false,
            region_hint: false,
            refused: Vec::new(),
            bound: Vec::new(),
            instance: None,
        }
    }

    /// An element of `key`'s tag with `attributes`, the key's, and
    /// the key's shape refusal, if any, recorded.
    pub(crate) fn keyed(key: &'static StyleKey, attributes: Attributes) -> Self {
        let mut element = Self::tagged(Cow::Borrowed(key.tag));
        element.attributes = attributes;
        element.key = Some(key);
        let refusal = key.shape_refusal();
        (element.refused).extend(refusal.map(|r| format!("create_keyed_element: {r}")));
        element
    }

    /// [`Element::keyed`] for a materialised compact row, which keeps
    /// `keyed` to the mount's one caller (`instance_materialise.rs`).
    pub(crate) fn keyed_compact(key: &'static StyleKey, attributes: Attributes) -> Self {
        let mut element = Self::tagged(Cow::Borrowed(key.tag));
        element.attributes = attributes;
        element.key = Some(key);
        let refusal = key.shape_refusal();
        (element.refused).extend(refusal.map(|r| format!("create_keyed_element: {r}")));
        element
    }
}

/// A node and its links. Siblings are a doubly linked list so moves and
/// removals are O(1).
pub(crate) struct Node {
    pub(crate) kind: Kind,
    pub(crate) parent: Option<NodeId>,
    pub(crate) first_child: Option<NodeId>,
    pub(crate) last_child: Option<NodeId>,
    pub(crate) previous: Option<NodeId>,
    pub(crate) next: Option<NodeId>,
}

impl Node {
    pub(crate) fn new(kind: Kind) -> Self {
        Self {
            kind,
            parent: None,
            first_child: None,
            last_child: None,
            previous: None,
            next: None,
        }
    }

    /// The reserved ids of a node-free instance rooted here (E712), in
    /// template order after the root; none for any other node.
    pub(crate) fn reserved_ids(&self) -> &[NodeId] {
        let instance = self.element().and_then(|e| e.instance.as_deref());
        instance.map_or(&[], |instance| instance.reserved())
    }

    pub(crate) fn element(&self) -> Option<&Element> {
        match &self.kind {
            Kind::Element(element) => Some(element),
            Kind::Text(_) => None,
        }
    }

    pub(crate) fn element_mut(&mut self) -> Option<&mut Element> {
        match &mut self.kind {
            Kind::Element(element) => Some(element),
            Kind::Text(_) => None,
        }
    }
}
