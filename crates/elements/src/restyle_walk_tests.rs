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
/// update after `rows` rows are put into a list of three, the document's
/// own walk list first changed by `before`.
fn putting_after(rows: usize, before: impl Fn(&mut Vec<NodeId>)) -> (usize, usize) {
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
    before(&mut doc.restyle_walk);
    let made = walk_lists();
    doc.update(VIEW).expect("updates");
    (walk_lists() - made, doc.update_counts().elements_restyled)
}

/// `putting_after` with the walk list as the last update left it.
fn putting(rows: usize) -> (usize, usize) {
    putting_after(rows, |_| ())
}

#[test]
fn twenty_rows_put_in_one_update_are_walked_with_no_list_a_row() {
    // When: twenty rows put in at once, and one
    let ((twenty, restyled), (one, _)) = (putting(20), putting(1));

    // Then: as many node lists were made for twenty as for one (the
    // debug build's checks make their own, the same number whatever the
    // rows), and each added element was restyled once
    assert_eq!(twenty, one);
    assert_eq!(restyled, 20 * 2, "two elements a row");
}

#[test]
fn a_restyle_walk_with_no_storage_for_its_list_is_counted_once() {
    // When: twenty rows put in with the walk's list kept, and with a new one
    let (kept, _) = putting(20);
    let (new, _) = putting_after(20, |list| *list = Vec::new());

    // Then: the pass counts the one list it makes, for all the rows; the
    // rest of both counts is the debug build's checks'
    assert_eq!(new, kept + 1);
}
