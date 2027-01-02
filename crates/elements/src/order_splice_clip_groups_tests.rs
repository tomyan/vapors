//! Rows freed from one scroller in a splice leave their clip parent's
//! group together (`clip_tree.rs` `spliced`): non-contiguous and
//! unsorted removals, removal with insertion in one update, and rows
//! put back. The debug build holds each spliced paint to a fresh one,
//! clip tree, steps, scene and hits included (`kept_paint_check.rs`);
//! each test checks a splice did the update and what a point hits.

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::update::Viewport;

const VIEWPORT: Viewport = Viewport {
    width: 200.0,
    height: 300.0,
    scale: 1.0,
};
const ROWS: usize = 30;
const ROW_HEIGHT: f32 = 20.0;
const CSS: &str = "body { margin: 0; } .list { width: 200px; height: 200px; overflow: auto; } \
                   .row { height: 20px; background-color: #eee; }";

/// A scroller of `ROWS` rows, each with a text, updated once.
fn page() -> (Document, NodeId, Vec<NodeId>) {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_stylesheet("t.css", CSS).expect("parses");
    let body = doc.body();
    let list = doc.create_element("div");
    doc.set_attribute(list, "class", "list");
    doc.append(body, list);
    let rows = (0..ROWS)
        .map(|at| row(&mut doc, &format!("row {at}")))
        .collect::<Vec<_>>();
    for &row in &rows {
        doc.append(list, row);
    }
    doc.update(VIEWPORT).expect("updates");
    (doc, list, rows)
}

fn row(doc: &mut Document, text: &str) -> NodeId {
    let row = doc.create_element("div");
    doc.set_attribute(row, "class", "row");
    let text = doc.create_text(text);
    doc.append(row, text);
    row
}

/// The row a point in the middle of the `at`th row's place hits.
fn hit_row(doc: &Document, at: usize) -> Option<NodeId> {
    #[expect(clippy::cast_precision_loss, reason = "a row index under 30")]
    let y = (at as f32 + 0.5) * ROW_HEIGHT;
    doc.hit([10.0, y])
}

/// A panic unless the last update was one order splice.
fn assert_spliced(doc: &Document) {
    let counts = doc.update_counts();
    assert_eq!(
        (
            counts.order_walks,
            counts.order_splices,
            counts.splices_declined
        ),
        (0, 1, 0),
        "walks, splices, declines: removing rows must splice the paint order \
         (order_splice.rs); reproduce: cargo test -p vapors-elements order_splice"
    );
}

#[test]
fn every_other_row_removed_leaves_the_rest_in_order() {
    // Given
    let (mut doc, _, rows) = page();

    // When
    for &row in rows.iter().step_by(2) {
        doc.remove(row);
    }
    doc.update(VIEWPORT).expect("updates");

    // Then
    assert_spliced(&doc);
    assert_eq!(hit_row(&doc, 0), Some(rows[1]));
    assert_eq!(hit_row(&doc, 4), Some(rows[9]));
}

#[test]
fn scattered_rows_removed_out_of_order_leave_the_rest_in_order() {
    // Given
    let (mut doc, _, rows) = page();

    // When
    for at in [17, 3, 25, 9, 0, 28, 4] {
        doc.remove(rows[at]);
    }
    doc.update(VIEWPORT).expect("updates");

    // Then: 1, 2, 5, 6, 7, 8, 10 ...
    assert_spliced(&doc);
    assert_eq!(hit_row(&doc, 0), Some(rows[1]));
    assert_eq!(hit_row(&doc, 2), Some(rows[5]));
    assert_eq!(hit_row(&doc, 6), Some(rows[10]));
}

#[test]
fn rows_removed_and_put_in_in_one_update_paint_in_document_order() {
    // Given
    let (mut doc, list, rows) = page();

    // When: every third row goes, and a new row goes before rows 1 and 7
    for &row in rows.iter().step_by(3) {
        doc.remove(row);
    }
    let (before_1, before_7) = (row(&mut doc, "new a"), row(&mut doc, "new b"));
    doc.insert_before(list, before_1, Some(rows[1]));
    doc.insert_before(list, before_7, Some(rows[7]));
    doc.update(VIEWPORT).expect("updates");

    // Then: new a, 1, 2, 4, 5, new b, 7
    assert_spliced(&doc);
    assert_eq!(hit_row(&doc, 0), Some(before_1));
    assert_eq!(hit_row(&doc, 5), Some(before_7));
    assert_eq!(hit_row(&doc, 6), Some(rows[7]));
}

#[test]
fn all_but_the_last_row_removed_then_rows_put_back_paint_in_document_order() {
    // Given: every row but the last removed (a scroller left with no
    // rows declines the splice for its thumb)
    let (mut doc, list, rows) = page();
    for &row in &rows[..ROWS - 1] {
        doc.remove(row);
    }
    doc.update(VIEWPORT).expect("updates");
    assert_spliced(&doc);
    assert_eq!(hit_row(&doc, 0), Some(rows[ROWS - 1]));

    // When: as many rows put back before it
    let back: Vec<NodeId> = (1..ROWS)
        .map(|at| row(&mut doc, &format!("back {at}")))
        .collect();
    for &row in &back {
        doc.insert_before(list, row, Some(rows[ROWS - 1]));
    }
    doc.update(VIEWPORT).expect("updates");

    // Then
    assert_spliced(&doc);
    assert_eq!(hit_row(&doc, 0), Some(back[0]));
    assert_eq!(hit_row(&doc, 9), Some(back[9]));
}

#[test]
fn a_row_edited_after_rows_were_removed_paints_as_a_fresh_list() {
    // Given: every other row removed
    let (mut doc, _, rows) = page();
    for &row in rows.iter().step_by(2) {
        doc.remove(row);
    }
    doc.update(VIEWPORT).expect("updates");

    // When: one remaining row's text changes
    let text = doc.children(rows[3])[0];
    doc.set_text(text, "edited");
    doc.update(VIEWPORT).expect("updates");

    // Then
    assert_eq!(hit_row(&doc, 1), Some(rows[3]));
}
