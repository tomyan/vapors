//! A splice that removes rows finds their steps in the kept order in one pass over the labels,
//! not by one binary search for each (`order_splice.rs` `removals`, `label_places.rs`).

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::kept_order::POSITION_CALLS;
use crate::update::Viewport;

const VIEWPORT: Viewport = Viewport {
    width: 200.0,
    height: 200.0,
    scale: 1.0,
};
const ROWS: usize = 60;
const CSS: &str = "body { margin: 0; } .list { width: 200px; height: 100px; overflow: auto; } \
                   .row { height: 40px; background-color: #eee; }";

fn page() -> (Document, Vec<NodeId>) {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_stylesheet("t.css", CSS).expect("parses");
    let body = doc.body();
    let list = doc.create_element("div");
    doc.set_attribute(list, "class", "list");
    doc.append(body, list);
    let rows: Vec<NodeId> = (0..ROWS)
        .map(|at| {
            let row = doc.create_element("div");
            doc.set_attribute(row, "class", "row");
            let text = doc.create_text(&format!("row {at}"));
            doc.append(row, text);
            doc.append(list, row);
            row
        })
        .collect();
    doc.update(VIEWPORT).expect("updates");
    (doc, rows)
}

#[test]
fn rows_removed_are_found_in_the_kept_order_without_a_search_each() {
    // Given
    let (mut doc, rows) = page();

    // When: every third row goes, a run of freed steps each
    for row in rows.iter().step_by(3).copied() {
        doc.remove(row);
    }
    POSITION_CALLS.with(|calls| calls.set(0));
    doc.update(VIEWPORT).expect("updates");

    // Then: 20 rows, two steps a slot, were 80 searches or more
    let searches = POSITION_CALLS.with(std::cell::Cell::get);
    assert!(
        searches < 10,
        "{searches} binary searches for 20 removed rows"
    );
    assert_eq!(doc.update_counts().order_splices, 1);
}

#[test]
fn rows_whose_slots_are_not_in_paint_order_are_removed_correctly() {
    // Given: a freed slot taken again by a row put first, so slot order and paint order differ
    let (mut doc, mut rows) = page();
    doc.remove(rows[10]);
    doc.update(VIEWPORT).expect("updates");
    let list = doc.parent(rows[0]).expect("the list");
    let first = doc.create_element("div");
    doc.set_attribute(first, "class", "row");
    doc.insert_before(list, first, Some(rows[0]));
    doc.update(VIEWPORT).expect("updates");
    rows[10] = first;

    // When: it goes with rows after it, in one update
    for row in [first, rows[0], rows[1], rows[20], rows[21]] {
        doc.remove(row);
    }
    doc.update(VIEWPORT).expect("updates");

    // Then: the debug build held the spliced order to a walked one; one splice did it
    assert_eq!(doc.update_counts().order_splices, 1);
}
