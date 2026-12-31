//! The arena's slot (E712): a reserved state costs no byte per slot,
//! an engine read of a reserved id refuses naming its call, and with no
//! id reserved a read checks its id once, as before reserved ids.

use super::{Arena, Slot, index_of};
use crate::document::Document;
use crate::node::{Element, Kind, Node};
use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "with no id reserved, Arena::reserved_of answers before looking the slot up, so a Dom read \
    checks its id once (arena.rs reserved_of); reproduce: cargo nextest run -p vapors-elements arena::tests";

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

#[test]
fn a_read_in_a_document_with_no_reserved_id_checks_its_id_once() {
    // Given: a document with no reserved id
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let div = doc.create_element("div");
    doc.insert_before(body, div, None);
    let before = doc.arena.lookups.get();

    // When
    let parent = doc.parent(div);

    // Then
    assert_eq!(parent, Some(body));
    assert_eq!(doc.arena.lookups.get() - before, 1, "{FIX}");
}

#[test]
fn a_resolved_read_in_a_document_with_no_reserved_id_checks_its_id_once() {
    // Given: a document with no reserved id
    let mut doc = Document::new(FontSystem::bundle_only());
    let div = doc.create_element("div");
    let before = doc.arena.lookups.get();

    // When: a read through Document::resolve
    let tag = doc.tag(div);

    // Then
    assert_eq!(tag, Some("div"));
    assert_eq!(doc.arena.lookups.get() - before, 1, "{FIX}");
}

#[test]
fn once_an_id_is_reserved_a_nodes_id_and_a_reserved_id_are_told_apart() {
    // Given: a node and an id reserved under it
    let mut arena = Arena::default();
    let node = arena.insert(Node::new(Kind::Element(Element::new("div"))));
    let reserved = arena.reserve(node, 1);

    // When
    let of_node = arena.reserved_of(node, "a test read");
    let of_reserved = arena.reserved_of(reserved, "a test read");

    // Then
    assert_eq!(of_node, None, "{FIX}");
    assert_eq!(of_reserved, Some((index_of(node), 1)), "{FIX}");
}

#[test]
#[should_panic(expected = "style_key: node")]
fn with_nothing_ever_compact_a_mutation_of_a_removed_id_panics_naming_its_first_read() {
    // Given: a node removed from a document no instance mounted compact
    // in, where the compact lookups are skipped (instance.rs
    // compact_mounted)
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let div = doc.create_element("div");
    doc.insert_before(body, div, None);
    doc.remove(div);

    // When: the panic names set_attribute's first read, as every build
    // without the compact machinery named it
    doc.set_attribute(div, "title", "x");
}
