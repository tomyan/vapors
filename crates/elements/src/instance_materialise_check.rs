//! A debug check of making a compact row ordinary (N1 §3.1): the
//! refusals its rebuilt members receive are the ones its compact mount
//! kept.

use vapors_dom::NodeId;

use crate::document::Document;

impl Document {
    /// The refusals the rebuilt members received, in template order,
    /// equal the ones the compact mount kept for them (N1 §3.1): one
    /// answer, given by `create_keyed_element`'s texts in both places.
    pub(super) fn check_rebuilt_refusals(
        &self,
        root: NodeId,
        members: &[NodeId],
        stored: &[String],
    ) {
        let rebuilt: Vec<&String> = members
            .iter()
            .filter_map(|&id| self.arena.get(id, "make_ordinary").element())
            .flat_map(|element| element.refused.iter())
            .collect();
        let stored: Vec<&String> = stored.iter().collect();
        assert_eq!(
            rebuilt, stored,
            "make_ordinary: {root:?}'s rebuilt members refuse other than its compact mount kept (instance_mount_compact.rs member_refusals)"
        );
    }
}
