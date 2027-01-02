//! A node-free order row (of 40) mounted outside a keyed block after two
//! adjacent rows are removed and before any insert marks the removals:
//! the row reserves before its insert marks the records, so it takes a
//! recorded neighbour's slot first. That neighbour's old id is refused
//! by generation, the new row holds new ids, and the update starts one
//! or two walks for its one removed run.
use super::instance_rows_order::order_row_roots;
use super::instance_rows_removed_reuse::{FIX, slot};
use super::instance_rows_removed_runs::mounted;
use crate::app::Mounted;
use crate::headless::refresh;
use vapors_dom::NodeId;
use vapors_elements::Document;

/// What the direct mount left: the removed rows' ids, the second
/// removed row (the first row's recorded next sibling), and the new
/// row's ids.
struct DirectMount {
    removed: Vec<NodeId>,
    recorded_next: NodeId,
    new_row: Vec<NodeId>,
    walks: (usize, usize),
}

/// A root's id and its reserved ids.
fn ids_of(doc: &Document, root: NodeId) -> Vec<NodeId> {
    std::iter::once(root)
        .chain(doc.reserved_ids(root))
        .collect()
}

/// Two adjacent rows removed through the document, and an order row
/// mounted where they stood: the new row reserves its ids (its last
/// reservation pops the second row's root slot, which the first row's
/// record names as its next sibling), then its insert marks the records.
/// A keyed block's own update never reaches this: each row it creates
/// inserts its marker text first (`vapors_dom` blocks/rows.rs `create`),
/// which marks the records before any reservation. The rows are removed
/// past their keyed block, which the test does not update again.
fn rows_removed_then_a_row_mounted_into_their_slots(mounted: &Mounted) -> DirectMount {
    let rows = order_row_roots(&mounted.document.borrow());
    let removed = remove_rows_1_and_2(mounted, &rows);
    mount_a_row_before(mounted, rows[3]);
    refresh(mounted);
    let doc = mounted.document.borrow();
    let new_root = order_row_roots(&doc)
        .into_iter()
        .find(|root| !rows.contains(root));
    let new_row = ids_of(
        &doc,
        new_root.expect("the mounted row among the node-free roots"),
    );
    DirectMount {
        removed,
        recorded_next: rows[2],
        new_row,
        walks: Document::e712_removal_marks_taken(),
    }
}

/// Rows 1 and 2 removed through the document, the walk counter cleared
/// first; their ids.
fn remove_rows_1_and_2(mounted: &Mounted, rows: &[NodeId]) -> Vec<NodeId> {
    let doc = &mounted.document;
    let removed = [rows[1], rows[2]]
        .iter()
        .flat_map(|&root| ids_of(&doc.borrow(), root))
        .collect();
    let parent = doc.borrow().parent(rows[1]);
    let parent = parent.expect(
        "an order row has the list as its parent; see crates/gui-bench-app/ui/orders_card.wisp",
    );
    assert_eq!(
        doc.borrow().parent(rows[3]),
        Some(parent),
        "rows 1 to 3 share the list\n{FIX}"
    );
    let _ = Document::e712_removal_marks_taken();
    vapors_dom::Dom::remove(&mut *doc.borrow_mut(), rows[1]);
    vapors_dom::Dom::remove(&mut *doc.borrow_mut(), rows[2]);
    removed
}

/// An order row mounted before `before`, under `before`'s parent.
fn mount_a_row_before(mounted: &Mounted, before: NodeId) {
    let doc = &mounted.document;
    let parent = doc.borrow().parent(before);
    let parent = parent.expect(
        "`before` is an order row in the list; see crates/gui-bench-app/ui/orders_card.wisp",
    );
    let props = crate::order_row::OrderRowProps {
        index: 1,
        amount_at_end: false,
    };
    // owned_by_parent: the drop here leaves the row's owner alone (with
    // no owner current it is a root owner, never disposed, never read)
    let _ = crate::order_row::OrderRow::mount_before(doc, parent, Some(before), props)
        .owned_by_parent();
}

#[test]
fn a_row_mounted_before_marking_takes_a_recorded_neighbours_slot_under_a_new_id() {
    // Given
    let mounted = mounted();
    let (_, slots, _) = mounted.document.borrow().slot_bytes();

    // When
    let mount = rows_removed_then_a_row_mounted_into_their_slots(&mounted);

    // Then
    let doc = mounted.document.borrow();
    assert_eq!(
        doc.slot_bytes().1,
        slots,
        "the new row takes the removed rows' slots\n{FIX}"
    );
    assert!(
        mount
            .new_row
            .iter()
            .any(|&id| slot(id) == slot(mount.recorded_next)),
        "the new row does not hold the recorded neighbour's slot: the test no longer reaches the reuse\n{FIX}"
    );
    assert!(
        mount.removed.iter().all(|&id| !doc.contains(id)),
        "a removed row's id still resolves\n{FIX}"
    );
    assert!(
        mount.new_row.iter().all(|id| !mount.removed.contains(id)),
        "the new row holds a removed row's id\n{FIX}"
    );
}

#[test]
fn a_row_mounted_before_marking_into_a_recorded_neighbours_slot_starts_one_or_two_walks() {
    // Given
    let mounted = mounted();

    // When: the debug build's restyle check holds the narrowed restyle
    // to a full one in the refresh
    let mount = rows_removed_then_a_row_mounted_into_their_slots(&mounted);

    // Then
    let (walks, marked) = mount.walks;
    assert!(
        (1..=2).contains(&walks),
        "{walks} sibling walks ({marked} marks) for one removed run of two rows\n{FIX}"
    );
}
