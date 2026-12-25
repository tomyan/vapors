//! A box whose answer cannot depend on its parent's width keeps it when
//! only that width changes, while its content still fits; every page is
//! compared with one laid out once at the final width.

use vapors_dom::NodeId;

use super::width_free_page::{FIX, assert_as_fresh, at, div, laid_out, page};
use crate::document::Document;

/// A row of the parent's width holding one absolutely placed cell at a
/// fixed left, its one line of text sized to fit (the Orders cells).
const CELL: &str = "body { margin: 0 } .row { position: relative; height: 40px } \
    .cell { position: absolute; left: 24px; top: 0; height: 40px; display: flex; align-items: center; font-size: 14px }";

fn cell_page(doc: &mut Document, body: NodeId) {
    let row = div(doc, body, "row", None);
    div(doc, row, "cell", Some("Ada Lovelace"));
}

/// The cell's node, and its width as laid out, unrounded.
fn cell(doc: &Document) -> (NodeId, f32) {
    let row = doc.children(doc.body())[0];
    let cell = doc.children(row)[0];
    let slot = doc.boxes.slot_of(cell).expect("a box");
    (cell, doc.boxes.placed.boxes[slot].layout.size.width)
}

/// The cell page laid out at `from`, then at `to`: whether the cell was
/// laid out again, after comparing the page with a fresh one at `to`.
fn relaid(
    css: &str,
    build: &dyn Fn(&mut Document, NodeId),
    node: &dyn Fn(&Document) -> NodeId,
    from: f32,
    to: f32,
) -> bool {
    let mut doc = page(css, from, build);
    doc.update(at(to)).expect("updates");
    assert_as_fresh(&doc, css, to, build, &format!("{from} -> {to} px"));
    laid_out(&doc, node(&doc))
}

fn the_cell(doc: &Document) -> NodeId {
    cell(doc).0
}

#[test]
fn a_fitting_cell_at_a_fixed_left_is_not_laid_out_again_when_its_row_narrows() {
    // Given / When / Then
    assert!(
        !relaid(CELL, &cell_page, &the_cell, 300.0, 200.0),
        "the cell was laid out again; {FIX}"
    );
}

#[test]
fn a_fitting_cell_at_a_fixed_left_is_not_laid_out_again_when_its_row_widens() {
    // Given / When / Then
    assert!(
        !relaid(CELL, &cell_page, &the_cell, 200.0, 300.0),
        "the cell was laid out again; {FIX}"
    );
}

#[test]
fn a_cell_is_laid_out_again_only_while_its_row_leaves_it_more_than_its_width() {
    // Given: the row width at which the cell's space equals its width
    let width = cell(&page(CELL, 300.0, &cell_page)).1;
    let exact = width + 24.0;
    assert_eq!(
        exact - 24.0,
        width,
        "the boundary is not exact in f32; pick another text; {FIX}"
    );
    // When / Then: at and under the boundary the cell is laid out again; over it, kept
    for (to, expected) in [
        (exact, true),
        (exact - 1.0 / 64.0, true),
        (exact + 1.0 / 64.0, false),
        (exact - 1.0, true),
        (exact + 1.0, false),
    ] {
        let again = relaid(CELL, &cell_page, &the_cell, 300.0, to);
        assert_eq!(
            again, expected,
            "narrowed to {to} px (boundary {exact}); {FIX}"
        );
    }
}

#[test]
fn a_cell_whose_text_wrapped_when_laid_out_is_laid_out_again_when_its_row_widens() {
    // Given: narrow enough that the text wraps, each line still fitting,
    // so the cell fills its space exactly
    let wrapped = 24.0 + cell(&page(CELL, 300.0, &cell_page)).1 - 10.0;
    // When / Then
    assert!(
        relaid(CELL, &cell_page, &the_cell, wrapped, 300.0),
        "a wrapped cell was kept; {FIX}"
    );
}

/// Two items too wide together for a narrow row: they shrink.
const SHRUNK: &str =
    "body { margin: 0 } .row { display: flex } .item { flex: 0 1 auto; font-size: 14px }";

fn shrunk_page(doc: &mut Document, body: NodeId) {
    let row = div(doc, body, "row", None);
    div(doc, row, "item", Some("a long first item of text"));
    div(doc, row, "item", Some("a long second item of text"));
}

fn first_item(doc: &Document) -> NodeId {
    doc.children(doc.children(doc.body())[0])[0]
}

#[test]
fn a_shrunk_flex_item_is_laid_out_again_when_its_row_widens() {
    // Given / When / Then
    assert!(
        relaid(SHRUNK, &shrunk_page, &first_item, 150.0, 600.0),
        "a shrunk item was kept; {FIX}"
    );
}

/// The flat4 shape: three start-packed spans that neither grow nor wrap.
const ROW: &str = "body { margin: 0 } .card { display: flex; gap: 8px; padding: 6px 10px; font-size: 14px } .part { font-size: 13px }";

fn row_page(doc: &mut Document, body: NodeId) {
    let card = div(doc, body, "card", None);
    for words in ["part 1", "part 2", "part 3"] {
        div(doc, card, "part", Some(words));
    }
}

fn first_part(doc: &Document) -> NodeId {
    first_item(doc)
}

#[test]
fn start_packed_items_are_kept_while_they_fit_and_laid_out_again_once_they_shrink() {
    // Given / When / Then
    assert!(
        !relaid(ROW, &row_page, &first_part, 300.0, 200.0),
        "a fitting item was laid out again; {FIX}"
    );
    assert!(
        relaid(ROW, &row_page, &first_part, 300.0, 60.0),
        "a shrunk item was kept; {FIX}"
    );
}

/// One item whose text, at 14 px, is about 160 px wide: in a narrower
/// row it shrinks to fill the row and wraps.
const ALONE: &str =
    "body { margin: 0 } .row { display: flex } .item { flex: 0 1 auto; font-size: 14px }";

fn alone_page(doc: &mut Document, body: NodeId) {
    let row = div(doc, body, "row", None);
    div(doc, row, "item", Some("a long first item of text"));
}

#[test]
fn an_item_kept_wide_then_shrunk_answers_as_fresh_when_its_row_widens_back() {
    // Given: the row laid out at 600 px, where its item fits, then
    // narrowed until the item shrinks to fill it, an answer stored only
    // under its exact key
    let mut doc = page(ALONE, 600.0, &alone_page);
    doc.update(at(100.0)).expect("updates");
    // When: widened to where it fits again, asked at the size it had at
    // 600 px
    doc.update(at(580.0)).expect("updates");
    // Then: not the 600 px final answer over text laid out shrunk
    assert_as_fresh(&doc, ALONE, 580.0, &alone_page, "widened back");
}
