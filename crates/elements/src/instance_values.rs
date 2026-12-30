//! What an instance's root holds of its values: the record alone when
//! its subtree is built node by node, or, when node-free (the E712 proof
//! mode), the record, its template elements' styles and its reserved
//! ids, each shared with a deferred row's record
//! (`layout/row_record_members.rs`), which tells a replaced one apart by
//! pointer. An ordinary instance allocates none of the three.

use std::rc::Rc;

use vapors_dom::NodeId;
use vapors_dom::instance::Record;

use super::{Instance, InstanceStyles};

/// An instance's values, as its subtree is built.
pub(crate) enum Values {
    /// Its subtree built node by node.
    Ordinary(Record),
    /// Its descendants have no node.
    NodeFree(NodeFree),
}

/// A node-free instance's values.
pub(crate) struct NodeFree {
    pub(crate) record: Rc<Record>,
    /// Its template elements' styles (`instance_restyle.rs`), replaced
    /// whole by a restyle.
    pub(crate) styles: Rc<InstanceStyles>,
    /// The reserved id of each template node after the root, in template
    /// order (`Arena::reserve`); freed with the root.
    pub(crate) reserved: Rc<[NodeId]>,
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

impl Instance {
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

    /// [`Self::node_free`], to replace its styles.
    pub(crate) fn node_free_mut(&mut self) -> Option<&mut NodeFree> {
        match &mut self.values {
            Values::NodeFree(values) => Some(values),
            Values::Ordinary(_) => None,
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
