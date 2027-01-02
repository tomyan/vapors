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

/// How many children a block container or flex column needs before its
/// lane frames them (`vapors-elements` `layout/lane.rs`, which reads it
/// here). A region refuses a box with this many children, as framing
/// them needs boxes of their own (`layout/region_build.rs`), so the
/// compiler gives no template of its own to a subtree holding such an
/// element (`instance_subtrees.rs`).
pub const FRAMED_CHILDREN: usize = 32;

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

/// One instance's values, read by slot: its holes' texts in one buffer,
/// then one array of each hole's end and each bound value, then the
/// toggles as bits. One copy per text and two allocations a record,
/// whatever the template (E712 S1 measured the forms).
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    texts: Box<str>,
    ends: Box<[u32]>,
    bound: Box<[BoundValue]>,
    toggles: u64,
}

/// Builds a [`Record`] in slot order: each hole's text written straight
/// into the buffer, then the bound values, then the toggles.
#[derive(Debug, Default)]
pub struct RecordBuilder {
    texts: String,
    ends: Vec<u32>,
    bound: Vec<BoundValue>,
    toggles: u64,
    toggle_count: u16,
}

impl RecordBuilder {
    /// A builder for `holes` texts and `bound` values.
    #[must_use]
    pub fn new(holes: usize, bound: usize) -> Self {
        Self {
            ends: Vec::with_capacity(holes),
            bound: Vec::with_capacity(bound),
            ..Self::default()
        }
    }

    /// The next hole's text, as its `Display` shows it.
    ///
    /// # Panics
    /// When a record's texts pass 4 GiB.
    #[must_use]
    pub fn text(mut self, shown: &dyn std::fmt::Display) -> Self {
        use std::fmt::Write as _;
        write!(self.texts, "{shown}").expect("writing to a String cannot fail");
        let end = u32::try_from(self.texts.len()).expect("a record's texts are under 4 GiB");
        self.ends.push(end);
        self
    }

    /// The next bound value.
    #[must_use]
    pub fn bound(mut self, value: BoundValue) -> Self {
        self.bound.push(value);
        self
    }

    /// The next toggle.
    ///
    /// # Panics
    /// Past 64 toggles: the compiler's judge refuses a template of more
    /// in all (`instance_judge.rs`), so generated code never asks.
    #[must_use]
    pub fn toggle(mut self, on: bool) -> Self {
        assert!(
            self.toggle_count < 64,
            "a record holds at most 64 toggles; the compiler's instance judge refuses a template of more, so a record past them was not built by generated code"
        );
        self.toggles |= u64::from(on) << self.toggle_count;
        self.toggle_count += 1;
        self
    }

    /// The record.
    #[must_use]
    pub fn finish(self) -> Record {
        Record {
            texts: self.texts.into_boxed_str(),
            ends: self.ends.into_boxed_slice(),
            bound: self.bound.into_boxed_slice(),
            toggles: self.toggles,
        }
    }
}

impl Record {
    /// The text of hole slot `slot`.
    ///
    /// # Panics
    /// When the record has no such slot: the template and its record
    /// come from one generation, so this is a compiler fault.
    #[must_use]
    pub fn text(&self, slot: u16) -> &str {
        let at = usize::from(slot);
        let end = self.ends[at] as usize;
        let start = at
            .checked_sub(1)
            .map_or(0, |before| self.ends[before] as usize);
        &self.texts[start..end]
    }

    /// The value of bound slot `slot`.
    ///
    /// # Panics
    /// As [`Self::text`].
    #[must_use]
    pub fn bound(&self, slot: u16) -> BoundValue {
        self.bound[usize::from(slot)]
    }

    /// Whether toggle slot `slot` is on.
    #[must_use]
    pub fn toggle(&self, slot: u16) -> bool {
        self.toggles >> slot & 1 == 1
    }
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
