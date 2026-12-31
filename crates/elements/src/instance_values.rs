//! An instance and what its root holds of its values: the record alone
//! when its subtree is built node by node, or, when node-free, the
//! record, its template elements' styles and its reserved ids, each
//! shared with a deferred row's record (`layout/row_record_members.rs`),
//! which tells a replaced one apart by pointer. An ordinary instance
//! allocates none of the three.
//!
//! The values a deferred row's record compares (the template, and the
//! record, styles and reserved ids by pointer) are private to this
//! module. After mount they change at two writes alone, each recording
//! the root in the document's instance writes (`InstanceWrites`), which
//! the check after each pass reads (`layout/row_defer_written.rs`):
//! [`Instance::replace_styles`] and [`Instance::end_node_free`]; a
//! mounted instance's node-free values are reached by `&` alone, and
//! only the compact mount builds them (`NodeFree::new`). None of
//! the compared values holds interior mutability, so no value changes
//! behind an unchanged pointer: `Record` is plain data; the styles'
//! computed and used styles hold none but the computed styles'
//! allocation count (`style/styles.rs` `Counted::live`), which no row's
//! record answers with. A value a record answers with that read it, or
//! any `Cell` added to these values, would change unseen by the check.

use std::rc::Rc;

use vapors_dom::NodeId;
use vapors_dom::instance::{Record, Template};

use super::InstanceStyles;
use super::view::ViewElement;

/// The roots of the instances whose compared values changed since the
/// check after a pass last read them: a set, so writes while no check
/// runs (an update refused before it) stay bounded by the roots.
pub(crate) type InstanceWrites = rustc_hash::FxHashSet<NodeId>;

/// An instance's root's share: the template it was mounted from and
/// its values.
pub(crate) struct Instance {
    template: &'static Template,
    /// Its values: the record, and when node-free its styles and
    /// reserved ids.
    values: Values,
    /// Its template elements' attributes as their nodes would hold them,
    /// composed at the first query (`instance_queries.rs`): the record
    /// does not change after mount.
    pub(crate) views: std::cell::OnceCell<Vec<Option<ViewElement>>>,
}

/// An instance's values, as its subtree is built.
enum Values {
    /// Its subtree built node by node.
    Ordinary(Record),
    /// Its descendants have no node.
    NodeFree(NodeFree),
}

/// A node-free instance's values.
pub(crate) struct NodeFree {
    record: Rc<Record>,
    /// Its template elements' styles (`instance_restyle.rs`), replaced
    /// whole by a restyle.
    styles: Rc<InstanceStyles>,
    /// The reserved id of each template node after the root, in template
    /// order (`Arena::reserve`); freed with the root.
    reserved: Rc<[NodeId]>,
    /// Whether the style pass's verdict has admitted it: a later refusal
    /// is then an invalidation (`restyle_pass.rs`).
    pub(crate) admitted: bool,
    /// Its template elements' refusals below the root, in template order,
    /// as the ordinary mount keeps them on each member node
    /// (`instance_mount_compact.rs`); reported after the root's own
    /// (`check.rs` `check_node`). A materialise makes them again on the
    /// new nodes (`create_keyed_in`).
    pub(crate) member_refused: Box<[String]>,
    /// The proof mode's refusal at mount: the compact mount's clause a
    /// row of this template fails (`instance_mount_compact.rs`
    /// `member_clause`); the style pass reports it while the row is
    /// compact (`proof_mount_refusal`).
    #[cfg(feature = "e712-node-free")]
    pub(crate) mount_refused: Option<String>,
}

impl NodeFree {
    /// The values of a compact row at mount: no styles yet, not admitted.
    pub(super) fn new(
        record: Record,
        reserved: Box<[NodeId]>,
        member_refused: Box<[String]>,
    ) -> Self {
        Self {
            record: Rc::new(record),
            styles: Rc::default(),
            reserved: reserved.into(),
            admitted: false,
            member_refused,
            #[cfg(feature = "e712-node-free")]
            mount_refused: None,
        }
    }

    pub(crate) fn record_rc(&self) -> &Rc<Record> {
        &self.record
    }

    pub(crate) fn styles_rc(&self) -> &Rc<InstanceStyles> {
        &self.styles
    }

    pub(crate) fn reserved_rc(&self) -> &Rc<[NodeId]> {
        &self.reserved
    }

    /// These values with the proof mode's refusal at mount.
    #[cfg(feature = "e712-node-free")]
    pub(super) fn refused_at_mount(self, mount_refused: Option<String>) -> Self {
        Self {
            mount_refused,
            ..self
        }
    }
}

impl Instance {
    /// An instance built node by node, holding `record`.
    pub(crate) fn ordinary(template: &'static Template, record: Record) -> Self {
        Self::of(template, Values::Ordinary(record))
    }

    /// A compact instance holding `values`.
    pub(crate) fn compact(template: &'static Template, values: NodeFree) -> Self {
        Self::of(template, Values::NodeFree(values))
    }

    fn of(template: &'static Template, values: Values) -> Self {
        Self {
            template,
            values,
            views: std::cell::OnceCell::new(),
        }
    }

    pub(crate) fn template(&self) -> &'static Template {
        self.template
    }

    /// Ends its node-free state, its root `root`, recording `root` in
    /// `writes`: it holds its record alone after, and its attributes are
    /// composed again. The node-free values it held; `None` when it held
    /// none, and nothing is recorded then.
    pub(crate) fn end_node_free(
        &mut self,
        root: NodeId,
        writes: &mut InstanceWrites,
    ) -> Option<NodeFree> {
        let Values::NodeFree(free) = &self.values else {
            return None;
        };
        let ordinary = Values::Ordinary((*free.record).clone());
        let Values::NodeFree(free) = std::mem::replace(&mut self.values, ordinary) else {
            unreachable!("matched as node-free above");
        };
        self.views = std::cell::OnceCell::new();
        writes.insert(root);
        Some(free)
    }

    /// Its record: the values its template's holes and toggles read.
    pub(crate) fn record(&self) -> &Record {
        match &self.values {
            Values::Ordinary(record) => record,
            Values::NodeFree(values) => &values.record,
        }
    }

    /// Its node-free values, when its descendants have no node.
    pub(crate) fn node_free(&self) -> Option<&NodeFree> {
        match &self.values {
            Values::NodeFree(values) => Some(values),
            Values::Ordinary(_) => None,
        }
    }

    /// Replaces its node-free styles with `styles`, its root `root`,
    /// recording `root` in `writes`: the one write of its styles after
    /// mount.
    ///
    /// # Panics
    /// When it is not node-free: only a compact instance has styles.
    pub(crate) fn replace_styles(
        &mut self,
        root: NodeId,
        styles: InstanceStyles,
        writes: &mut InstanceWrites,
    ) {
        let free = self.node_free_values_mut("replace_styles");
        free.styles = Rc::new(styles);
        writes.insert(root);
    }

    /// Notes the style pass's verdict, `admitted` or not; whether an
    /// earlier verdict admitted it.
    ///
    /// # Panics
    /// When it is not node-free.
    pub(crate) fn note_admitted(&mut self, admitted: bool) -> bool {
        let free = self.node_free_values_mut("note_admitted");
        let before = free.admitted;
        free.admitted |= admitted;
        before
    }

    fn node_free_values_mut(&mut self, by: &str) -> &mut NodeFree {
        match &mut self.values {
            Values::NodeFree(values) => values,
            Values::Ordinary(_) => panic!("{by}: an ordinary instance has no node-free values"),
        }
    }

    pub(crate) fn is_node_free(&self) -> bool {
        self.node_free().is_some()
    }

    /// Its template elements' styles, when node-free.
    pub(crate) fn styles(&self) -> Option<&InstanceStyles> {
        self.node_free().map(|values| &*values.styles)
    }

    /// Its reserved ids, when node-free; none otherwise.
    pub(crate) fn reserved(&self) -> &[NodeId] {
        self.node_free().map_or(&[], |values| &values.reserved)
    }
}
