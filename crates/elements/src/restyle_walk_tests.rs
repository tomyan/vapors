//! Restyling and checking the subtrees an update adds makes no node
//! list for each: the restyle pass fills one list it keeps for the
//! pass, and the added subtrees are gathered into one.

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use crate::check::walk_lists;
use crate::document::Document;
use crate::update::Viewport;

const VIEW: Viewport = Viewport {
    width: 200.0,
    height: 100.0,
    scale: 1.0,
};

/// A row under `list`: a div holding a cell div with text.
fn row(doc: &mut Document, list: NodeId) {
    let row = doc.create_element("div");
    let cell = doc.create_element("div");
    let text = doc.create_text("cell");
    doc.append(cell, text);
    doc.append(row, cell);
    doc.append(list, row);
}

/// The node lists the walks make, and the elements restyled, in the
/// update after `rows` rows are put into a list of three.
fn putting(rows: usize) -> (usize, usize) {
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let list = doc.create_element("div");
    doc.append(body, list);
    for _ in 0..3 {
        row(&mut doc, list);
    }
    doc.update(VIEW).expect("updates");
    for _ in 0..rows {
        row(&mut doc, list);
    }
    let before = walk_lists();
    doc.update(VIEW).expect("updates");
    (walk_lists() - before, doc.update_counts().elements_restyled)
}

#[test]
fn twenty_rows_put_in_one_update_are_walked_with_no_list_a_row() {
    // When: twenty rows put in at once, and one
    let ((twenty, restyled), (one, _)) = (putting(20), putting(1));

    // Then: as many node lists were made for twenty as for one (the
    // debug build's checks make their own, the same number whatever the
    // rows), and each added element was restyled once
    assert!(one > 0, "the count of node lists counts none");
    assert_eq!(twenty, one);
    assert_eq!(restyled, 20 * 2, "two elements a row");
}
