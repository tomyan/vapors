//! Removing compact rows, rows made ordinary, and a run of both in one
//! update frees every id they held and every box (T9), with rows off
//! screen deferred or not.

use vapors_dom::{Dom, NodeId};

use super::{FIX, VIEWPORT, built};
use crate::document::Document;

/// The rows made ordinary by a write to their member before the removal.
const MADE_ORDINARY: [usize; 2] = [1, 4];
/// The rows removed: a compact row alone, an ordinary row alone, and a
/// run of three with an ordinary row between two compact ones.
const REMOVED: [usize; 5] = [10, 1, 3, 4, 5];

/// Every id `row` holds: its root and its members' ids, reserved while
/// compact, nodes once ordinary.
fn ids_of(doc: &Document, row: NodeId) -> Vec<NodeId> {
    let element = doc.arena.get(row, "cleanup test");
    let reserved = element.reserved_ids();
    if !reserved.is_empty() {
        return std::iter::once(row)
            .chain(reserved.iter().copied())
            .collect();
    }
    let mut ids = vec![row];
    let mut at = 0;
    while at < ids.len() {
        ids.extend(doc.children(ids[at]));
        at += 1;
    }
    ids
}

fn removed_rows_free_everything(defer: bool) {
    // Given: a selected list, two rows made ordinary by a write
    let (mut doc, rows) = built(defer, |doc| doc.select_compact(true));
    for row in MADE_ORDINARY {
        let name = doc.children(rows[row])[0];
        doc.set_attribute(name, "data-note", "changed");
    }
    doc.update(VIEWPORT).expect("the writes' update");
    let compact_removed = REMOVED
        .iter()
        .filter(|row| !MADE_ORDINARY.contains(row))
        .count();
    let held: Vec<NodeId> = REMOVED
        .iter()
        .flat_map(|&row| ids_of(&doc, rows[row]))
        .collect();
    let reserved = doc.arena.reserved();
    assert_eq!(held.len(), REMOVED.len() * 4, "four ids per row; {FIX}");
    for row in REMOVED {
        assert!(
            doc.boxes.slot_of(rows[row]).is_some(),
            "row {row} has a box first; {FIX}"
        );
    }

    // When
    for row in REMOVED {
        doc.remove(rows[row]);
    }
    doc.update(VIEWPORT).expect("the removals' update");

    // Then: no id held, no box kept, three reserved ids fewer per compact
    // row removed
    let case = if defer { "deferring" } else { "not deferring" };
    for node in held {
        assert!(
            !doc.arena.contains(node),
            "{case}: {node:?} is freed; {FIX}"
        );
        assert_eq!(
            doc.boxes.slot_of(node),
            None,
            "{case}: {node:?} keeps no box; {FIX}"
        );
    }
    assert_eq!(
        doc.arena.reserved(),
        reserved - 3 * compact_removed,
        "{case}: reserved ids; {FIX}"
    );
}

#[test]
fn removing_compact_rows_ordinary_rows_and_a_run_of_both_frees_their_ids_and_boxes() {
    removed_rows_free_everything(false);
    removed_rows_free_everything(true);
}
