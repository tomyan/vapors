//! Rows removed and mounted again in one update, mounted node-free at
//! 40 rows: the removal is marked at the restyle, after the new rows
//! have reserved the removed rows' slots. The new rows take those slots
//! under new ids, the update starts at most two sibling walks for its
//! one removed run, and it styles as a fresh mount does.
use super::instance_rows_node_free::assert_styles_match;
use super::instance_rows_removed_runs::{FIX, ROWS, mounted};
use crate::app::Mounted;
use crate::headless::refresh;
use vapors_dom::NodeId;
use vapors_elements::Document;

/// Every id the rows hold: their roots and their reserved ids.
fn row_ids(mounted: &Mounted) -> Vec<NodeId> {
    let doc = mounted.document.borrow();
    let roots = doc.node_free_root_ids();
    let reserved = roots.iter().flat_map(|&root| doc.reserved_ids(root));
    roots.iter().copied().chain(reserved).collect()
}

/// Every row removed and mounted again in one update: the search hides
/// them all and shows them all again before a restyle marks the
/// removal. The rows' ids before; the walks and marks the update took.
fn removed_and_mounted_in_one_update(mounted: &Mounted) -> (Vec<NodeId>, (usize, usize)) {
    let before = row_ids(mounted);
    let _ = Document::e712_removal_marks_taken();
    mounted.search.set("z".into());
    mounted.search.set(String::new());
    refresh(mounted);
    (before, Document::e712_removal_marks_taken())
}

#[test]
fn rows_removed_and_mounted_again_in_one_update_take_the_freed_slots_under_new_ids() {
    // Given
    let mounted = mounted();
    let (_, used, _) = mounted.document.borrow().slot_bytes();

    // When
    let (before, _) = removed_and_mounted_in_one_update(&mounted);

    // Then
    let doc = mounted.document.borrow();
    let after = row_ids(&mounted);
    assert_eq!(
        doc.slot_bytes().1,
        used,
        "the new rows take the removed rows' slots\n{FIX}"
    );
    assert_eq!(after.len(), before.len(), "every row mounted again\n{FIX}");
    assert!(
        before.iter().all(|&id| !doc.contains(id)),
        "a removed row's id still resolves\n{FIX}"
    );
    assert!(
        after.iter().all(|id| !before.contains(id)),
        "a new row holds a removed row's id\n{FIX}"
    );
}

#[test]
fn rows_removed_and_mounted_again_in_one_update_start_at_most_two_sibling_walks() {
    // Given
    let mounted = mounted();

    // When
    let (_, (walks, marked)) = removed_and_mounted_in_one_update(&mounted);

    // Then: one removed run, whatever reuses its slots
    assert!(
        walks <= 2,
        "{walks} sibling walks ({marked} marks) for one removed run\n{FIX}"
    );
}

#[test]
fn rows_removed_and_mounted_again_in_one_update_style_as_a_fresh_mount_does() {
    // Given
    let mounted = mounted();

    // When
    let _ = removed_and_mounted_in_one_update(&mounted);

    // Then
    let fresh = crate::app::mount_with(ROWS, true);
    refresh(&fresh);
    assert_styles_match(&mounted, &fresh, "removed and mounted in one update");
}

/// Two adjacent rows removed through the document, and an order row
/// mounted where they stood before any insert marks the removal: the
/// new row reserves its ids (popping the second row's freed slots, which
/// the first row's record names as its next sibling), then its insert
/// marks the records. A keyed block never reaches this: each row it
/// creates inserts its marker text first (`vapors_dom` blocks/rows.rs
/// `create`), which marks the records before any reservation.
fn rows_removed_then_a_row_mounted_into_their_slots(
    mounted: &Mounted,
) -> (Vec<NodeId>, (usize, usize)) {
    let rows = mounted.document.borrow().node_free_root_ids();
    let doc = &mounted.document;
    let removed: Vec<NodeId> = [rows[1], rows[2]]
        .iter()
        .flat_map(|&root| std::iter::once(root).chain(doc.borrow().reserved_ids(root)))
        .collect();
    let parent = doc.borrow().parent(rows[1]).expect("a row's parent");
    let _ = Document::e712_removal_marks_taken();
    vapors_dom::Dom::remove(&mut *doc.borrow_mut(), rows[1]);
    vapors_dom::Dom::remove(&mut *doc.borrow_mut(), rows[2]);
    let props = crate::order_row::OrderRowProps {
        index: 1,
        amount_at_end: false,
    };
    // kept by the page's owner, as a parent's generated code keeps it
    let _ = crate::order_row::OrderRow::mount_before(doc, parent, Some(rows[3]), props)
        .owned_by_parent();
    refresh(mounted);
    (removed, Document::e712_removal_marks_taken())
}

#[test]
fn a_row_mounted_into_a_recorded_neighbours_freed_slots_before_marking_takes_new_ids() {
    // Given
    let mounted = mounted();
    let (_, slots, _) = mounted.document.borrow().slot_bytes();

    // When
    let (removed, _) = rows_removed_then_a_row_mounted_into_their_slots(&mounted);

    // Then: the new row took freed slots, under new ids
    let doc = mounted.document.borrow();
    let now = doc.node_free_root_ids();
    let new_ids: Vec<NodeId> = now
        .iter()
        .flat_map(|&root| std::iter::once(root).chain(doc.reserved_ids(root)))
        .collect();
    assert_eq!(
        doc.slot_bytes().1,
        slots,
        "the new row takes the removed rows' slots\n{FIX}"
    );
    assert!(
        removed.iter().all(|&id| !doc.contains(id)),
        "a removed row's id still resolves\n{FIX}"
    );
    assert!(
        new_ids.iter().all(|id| !removed.contains(id)),
        "the new row holds a removed row's id\n{FIX}"
    );
}

#[test]
fn a_row_mounted_into_a_recorded_neighbours_freed_slots_before_marking_starts_at_most_two_walks() {
    // Given
    let mounted = mounted();

    // When: the debug build's restyle check holds the narrowed restyle
    // to a full one in the refresh
    let (_, (walks, marked)) = rows_removed_then_a_row_mounted_into_their_slots(&mounted);

    // Then
    assert!(
        (1..=2).contains(&walks),
        "{walks} sibling walks ({marked} marks) for one removed run of two rows\n{FIX}"
    );
}
