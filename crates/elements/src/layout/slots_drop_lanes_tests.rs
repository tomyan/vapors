//! A container built again drops its lane (`Placed::drop_lanes`): the
//! starts go back into its kept children's layouts, and the slots of
//! the children freed in the same update keep the vacant box they hold.

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use super::super::{Key, LayoutBox};
use crate::document::Document;
use crate::layout::lane::Lane;
use crate::layout::lane_page::{VIEWPORT, element};

/// Rows a removal before the last restyles (`:nth-child`), so the list
/// is built again rather than edited in place (`EditDecline::MarkedInside`).
const CSS: &str = "body { margin: 0; } .row { height: 20px; } .row:nth-child(3n) { height: 24px; }";

/// A list of `rows` rows under body, laid out once with its lanes on;
/// the list and its rows.
fn list_page(rows: usize) -> (Document, NodeId, Vec<NodeId>) {
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let list = element(&mut doc, body, "list", None);
    let rows = (0..rows)
        .map(|row| element(&mut doc, list, "row", Some(&format!("row {row}"))))
        .collect();
    doc.add_stylesheet("page.css", CSS).expect("parses");
    doc.update(VIEWPORT).expect("updates");
    (doc, list, rows)
}

fn slot(doc: &Document, node: NodeId) -> usize {
    let slot = doc.boxes.placed.slots.of(Key::Element(node));
    slot.unwrap_or_else(|| panic!("{node:?} holds no box"))
}

/// Whether the list's lane wrote its rows' starts, so dropping it
/// restores them.
fn lane_written(doc: &Document, list: NodeId) -> bool {
    let lanes = doc.boxes.placed.lanes.borrow();
    lanes
        .block
        .get(&slot(doc, list))
        .is_some_and(Lane::has_written)
}

#[test]
fn a_rebuilt_list_leaves_the_vacant_boxes_of_the_rows_freed_with_it_untouched() {
    // Given: 40 rows laid out by the list's lane, and the slots of a
    // run, a single row and the last row
    let (mut doc, list, rows) = list_page(40);
    assert!(lane_written(&doc, list), "the list's lane wrote its rows");
    let removed: Vec<NodeId> = rows[5..10]
        .iter()
        .chain([&rows[14], &rows[39]])
        .copied()
        .collect();
    let freed: Vec<usize> = removed.iter().map(|&row| slot(&doc, row)).collect();

    // When: they are removed, and the list built again in one update
    for &row in &removed {
        doc.remove(row);
    }
    doc.update(VIEWPORT).expect("updates");

    // Then
    assert!(
        doc.update_counts().children_edits_declined > 0,
        "the list was built again, not edited in place: {:?}",
        doc.update_counts().children_edit_decline
    );
    let vacant = LayoutBox::vacant().layout.location;
    for slot in freed {
        let held = &doc.boxes.placed.boxes[slot];
        assert!(
            doc.boxes.placed.slots.keys[slot].is_none(),
            "slot {slot} is free"
        );
        assert_eq!(
            held.layout.location, vacant,
            "slot {slot}: a start was written into it"
        );
    }
}
