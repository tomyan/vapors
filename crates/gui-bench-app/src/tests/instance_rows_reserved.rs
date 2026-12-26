//! A node-free row's descendants hold reserved ids (E712 R1, E716
//! review T3, T10, T11): one per template node after the root, freed
//! with the row in the same removal, refused by generation once freed,
//! and refused by name on an engine path that would read a node.
use crate::app::Mounted;
use crate::headless::refresh;
use vapors_dom::NodeId;

const ROWS: usize = 4;
/// An order row's template nodes after its root (`ui/order_row.wisp`):
/// the number cell, its span and text (3); the customer cell, avatar,
/// its text, the name's span and text (5); the status cell, pill and
/// text (3); the progress cell, track and fill (3); the amount cell,
/// its span and text (3).
const DESCENDANTS: usize = 17;

fn node_free() -> Mounted {
    let mounted = crate::app::mount_node_free(ROWS);
    refresh(&mounted);
    mounted
}

/// The first row's reserved ids.
fn first_reserved(mounted: &Mounted) -> Vec<NodeId> {
    let doc = mounted.document.borrow();
    doc.reserved_ids(doc.node_free_root_ids()[0])
}

#[test]
fn each_node_free_row_reserves_an_id_for_each_descendant() {
    // Given
    let mounted = node_free();
    let doc = mounted.document.borrow();

    // Then
    let rows = doc.node_free_roots();
    assert_eq!(doc.reserved_slots(), DESCENDANTS * rows);
    let ids = doc.reserved_ids(doc.node_free_root_ids()[0]);
    assert_eq!(ids.len(), DESCENDANTS);
    assert!(ids.iter().all(|&id| doc.contains(id)));
}

#[test]
fn a_removed_rows_reserved_ids_are_freed_in_the_removal() {
    // Given
    let mounted = node_free();
    let ids = first_reserved(&mounted);

    // When: the search hides every row
    mounted.search.set("z".into());

    // Then: freed in the edit, before any frame
    let doc = mounted.document.borrow();
    assert_eq!(doc.reserved_slots(), 0);
    assert!(ids.iter().all(|&id| !doc.contains(id)));
}

#[test]
fn a_freed_reserved_id_stays_refused_after_its_slot_is_reused() {
    // Given: a row's ids, the row removed and the rows mounted again
    let mounted = node_free();
    let ids = first_reserved(&mounted);
    mounted.search.set("z".into());
    refresh(&mounted);
    mounted.search.set(String::new());
    refresh(&mounted);

    // Then: the slots are reused, the old ids are not
    let doc = mounted.document.borrow();
    assert_eq!(doc.reserved_slots(), DESCENDANTS * doc.node_free_roots());
    assert!(ids.iter().all(|&id| !doc.contains(id)));
}

#[test]
#[should_panic(expected = "is the reserved id of template node")]
fn an_engine_read_of_a_reserved_id_refuses_naming_the_call() {
    // Given
    let mounted = node_free();
    let id = first_reserved(&mounted)[0];

    // When: a read that would take its node
    let _ = mounted.document.borrow().tag(id);
}

#[test]
#[should_panic(expected = "is not in the document")]
fn an_id_never_issued_refuses_naming_the_call() {
    // Given
    let mounted = node_free();

    // When
    let _ = mounted.document.borrow().tag(NodeId(u64::MAX));
}
