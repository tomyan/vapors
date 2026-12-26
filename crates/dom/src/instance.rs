//! One shared template and one record per instance (E712): what the
//! compiler emits for a component whose markup is plain elements and
//! text with every value fixed at mount (`vapors-compiler`'s
//! `instance_judge.rs`), and what the generated code hands the dom
//! instead of building the subtree node by node. Not for use outside
//! generated code.
//!
//! The template holds everything every instance shares: each node's
//! kind, key and parent, in the order today's generated code creates
//! them. The record holds what one instance does not share: its text
//! holes, bound values and toggles, read by slot.

use crate::{BoundProperty, BoundValue, StyleKey};

/// A component's element tree, shared by all its instances.
#[derive(Debug)]
pub struct Template {
    /// The component's file, as sites name it, for failure messages.
    pub site: &'static str,
    /// The nodes in creation order; node 0 is the root element.
    pub nodes: &'static [TemplateNode],
}

/// One node of a [`Template`].
#[derive(Debug)]
pub struct TemplateNode {
    /// The index of its parent in [`Template::nodes`]; `None` for the root.
    pub parent: Option<u16>,
    /// What it is.
    pub kind: TemplateKind,
}

/// What a template node is.
#[derive(Debug)]
pub enum TemplateKind {
    /// An element made from its key.
    Element(TemplateElement),
    /// Text fixed in the markup.
    Literal(&'static str),
    /// A `{name}` hole: the record's text at this slot.
    Hole(u16),
}

/// A template element: its key, how today's code creates it, and the
/// record slots its bindings and toggles read.
#[derive(Debug)]
pub struct TemplateElement {
    /// Its key, the same static the node-by-node path uses.
    pub key: &'static StyleKey,
    /// Which `Dom` call creates it.
    pub create: Create,
    /// Whether the compiler hints a hover fill (`Dom::hint_hover_fill`).
    pub hover_fill: bool,
    /// Whether the compiler hints a region root (`Dom::__hint_region_root`).
    pub region_root: bool,
    /// Its `style:` bindings: each property and the record's bound slot.
    pub bound: &'static [(BoundProperty, u16)],
    /// Its `class:` toggles: each class and the record's toggle slot.
    pub toggles: &'static [(&'static str, u16)],
}

/// The `Dom` call that creates a template element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Create {
    /// `Dom::create_keyed_element`.
    Keyed,
    /// `Dom::create_fixed_text_element`.
    FixedText,
    /// `Dom::create_baseline_text_row`.
    BaselineRow,
}

/// One instance's values, read by slot. Generated per component as a
/// struct with a field per value and a `match` per accessor.
pub trait InstanceRecord {
    /// The text of hole slot `slot`.
    fn text(&self, slot: u16) -> &str;
    /// The value of bound slot `slot`.
    fn bound(&self, slot: u16) -> BoundValue;
    /// Whether toggle slot `slot` is on.
    fn toggle(&self, slot: u16) -> bool;
}

impl Template {
    /// The root's key.
    ///
    /// # Panics
    /// When node 0 is not an element, which the compiler never emits.
    #[must_use]
    pub fn root(&self) -> &TemplateElement {
        match &self.nodes[0].kind {
            TemplateKind::Element(element) => element,
            _ => panic!(
                "template of {}: node 0 is not an element; the compiler emits the root first (instance_judge.rs)",
                self.site
            ),
        }
    }
}
