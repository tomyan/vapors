//! The arena's slot (E712): a reserved state costs no byte per slot.

use super::Slot;
use crate::node::Node;

#[test]
fn a_slot_that_may_be_reserved_is_no_larger_than_one_holding_an_optional_node() {
    // Then: the reserved state fits the node's niche
    assert_eq!(size_of::<Slot>(), size_of::<(u32, Option<Node>)>());
}
