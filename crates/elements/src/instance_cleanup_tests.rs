//! Removing compact rows, rows made ordinary, and a run of both in one
//! update frees every id they held and every box, with rows off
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

/// What `doc` holds: live ids, reserved ids, region records, the row
/// program's shapes, compact roots.
fn holdings(doc: &Document) -> [usize; 5] {
    [
        doc.arena.live(),
        doc.arena.reserved(),
        doc.boxes.regions.records().count(),
        doc.boxes.region_rows.len(),
        doc.compact_root_ids().len(),
    ]
}

/// Whether `doc`'s hover-fill sites, kept checks or shapes hold `node`:
/// the tables a removal's `forget_subtree` clears by arena nodes alone,
/// so no compact member may ever enter them.
fn kept_for(doc: &Document, node: NodeId) -> bool {
    let checks = &doc.checks;
    let sets = [
        &checks.marked,
        &checks.tree,
        &checks.style_attribute,
        &checks.styled,
    ];
    doc.hover_fill_sites.contains(&node)
        || sets.iter().any(|set| set.contains(&node))
        || doc.shapes.borrow().holds(node)
}

/// Removes the list holding `rows` from `doc` and updates.
fn remove_list(doc: &mut Document, rows: &[NodeId]) {
    let list = doc.parent(rows[0]).expect("the rows' list");
    doc.remove(list);
    doc.update(VIEWPORT).expect("the removal's update");
}

fn removed_list_frees_its_compact_rows(defer: bool) {
    // Given: the list with compact rows, and with rows of nodes
    let case = if defer { "deferring" } else { "not deferring" };
    let (mut compact, rows) = built(defer, |doc| doc.select_compact(true));
    let (mut nodes, node_rows) = built(defer, |doc| doc.select_compact(false));
    let held: Vec<NodeId> = rows.iter().flat_map(|&row| ids_of(&compact, row)).collect();
    assert!(
        compact.arena.reserved() > 0,
        "{case}: compact rows hold reserved ids; {FIX}"
    );
    let members = rows
        .iter()
        .flat_map(|&row| ids_of(&compact, row).split_off(1));
    for member in members {
        assert!(
            !kept_for(&compact, member),
            "{case}: {member:?} is kept for while compact; {FIX}"
        );
    }

    // When: the container goes, not the rows one by one
    remove_list(&mut compact, &rows);
    remove_list(&mut nodes, &node_rows);

    // Then: no id held and no box kept; nothing more held than by the
    // page of rows of nodes, and no reserved id
    for node in held {
        assert!(
            !compact.arena.contains(node),
            "{case}: {node:?} is freed; {FIX}"
        );
        assert_eq!(
            compact.boxes.slot_of(node),
            None,
            "{case}: {node:?} keeps no box; {FIX}"
        );
        assert!(
            !kept_for(&compact, node),
            "{case}: nothing is kept for {node:?}; {FIX}"
        );
    }
    assert_eq!(
        holdings(&compact),
        holdings(&nodes),
        "{case}: live, reserved, records, shapes, compact roots; {FIX}"
    );
    assert_eq!(compact.arena.reserved(), 0, "{case}: reserved ids; {FIX}");
}

#[test]
fn removing_the_container_of_compact_rows_frees_all_they_held_as_rows_of_nodes() {
    removed_list_frees_its_compact_rows(false);
    removed_list_frees_its_compact_rows(true);
}
