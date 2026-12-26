//! The arena's slot (E712): a reserved state costs no byte per slot,
//! and an engine read of a reserved id refuses naming its call (E716
//! review T11).

use super::{Arena, Slot};
use crate::node::Node;
use vapors_dom::NodeId;

#[test]
fn a_slot_that_may_be_reserved_is_no_larger_than_one_holding_an_optional_node() {
    // Then: the reserved state fits the node's niche
    assert_eq!(size_of::<Slot>(), size_of::<(u32, Option<Node>)>());
}

#[test]
#[should_panic(expected = "a test read: NodeId(0) is the reserved id of template node 1")]
fn an_engine_read_of_a_reserved_id_refuses_naming_the_call() {
    // Given: a reserved slot
    let mut arena = Arena::default();
    let reserved = arena.reserve(NodeId(7), 1);

    // When: a read that would take its node
    let _ = arena.get(reserved, "a test read");
}
