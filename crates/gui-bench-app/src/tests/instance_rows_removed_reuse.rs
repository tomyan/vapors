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
