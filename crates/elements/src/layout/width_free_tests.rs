//! A box whose answer cannot depend on its parent's width keeps it when
//! only that width changes, while its content still fits; every page is
//! compared with one laid out once at the final width.

use vapors_dom::NodeId;

use super::width_free_page::{FIX, assert_as_fresh, at, div, finals, page};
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
    let before = finals(&doc, node(&doc));
    doc.update(at(to)).expect("updates");
    assert_as_fresh(&doc, css, to, build, &format!("{from} -> {to} px"));
    finals(&doc, node(&doc)) > before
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

/// A width-free rule for a box without margins at scale 1, and an
/// input offering `room` px.
fn rule_and_input(room: f32) -> (super::width_free::Free, taffy::LayoutInput) {
    let free = super::width_free::Free::of(&taffy::Style::default(), 1.0);
    let input = taffy::LayoutInput {
        run_mode: taffy::RunMode::ComputeSize,
        available_space: taffy::Size {
            width: taffy::AvailableSpace::Definite(room),
            height: taffy::AvailableSpace::MaxContent,
        },
        ..taffy::LayoutInput::HIDDEN
    };
    (free, input)
}

/// An answer `width` px wide.
fn answer(width: f32) -> taffy::LayoutOutput {
    taffy::LayoutOutput::from_outer_size(taffy::Size {
        width,
        height: 20.0,
    })
}

#[test]
fn only_an_answer_that_left_more_than_the_fit_slack_of_its_room_is_stored_width_free() {
    // Given
    let (free, input) = rule_and_input(100.0);
    // When / Then: filling the room, or within the slack of it, may be constrained
    for (width, stored) in [
        (100.0, false),
        (100.0 - 1.0 / 128.0, false),
        (100.0 - 1.0 / 64.0, false),
        (100.0 - 1.0 / 32.0, true),
        (60.0, true),
    ] {
        assert_eq!(
            free.unconstrained(&input, &answer(width)),
            stored,
            "an answer {width} px wide in 100 px; {FIX}"
        );
    }
}

#[test]
fn a_width_free_answer_is_read_back_only_while_it_is_narrower_than_the_room() {
    // Given: an answer 60 px wide stored width-free
    let (free, at_100) = rule_and_input(100.0);
    let mut cache = taffy::Cache::new();
    cache.store(&super::width_free::key(&at_100), answer(60.0));
    // When / Then
    for (room, read) in [
        (60.0, false),
        (60.0 - 1.0 / 64.0, false),
        (60.0 + 1.0 / 64.0, true),
        (59.0, false),
        (61.0, true),
    ] {
        let (_, input) = rule_and_input(room);
        assert_eq!(
            free.lookup(&mut cache, &input).is_some(),
            read,
            "a 60 px answer in {room} px; {FIX}"
        );
    }
}
