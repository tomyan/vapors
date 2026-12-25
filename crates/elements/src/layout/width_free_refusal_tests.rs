//! Boxes whose answer may depend on their parent's width, and boxes
//! whose inputs changed, are laid out again on a narrowing; every page
//! is compared with one laid out once at the final width.

use vapors_dom::{Dom, NodeId};

use super::width_free_page::{FIX, assert_as_fresh, at, div, laid_out, page};
use crate::document::Document;

/// A row holding one box `.x` with a line of text, styled by `rule`
/// after the base: laid out at 300 px, then at 200 px.
fn narrowed(rule: &str) -> bool {
    let css = format!(
        "body {{ margin: 0 }} .row {{ position: relative; display: flex; height: 40px }} \
        .x {{ font-size: 14px }} {rule}"
    );
    let build = |doc: &mut Document, body: NodeId| {
        let row = div(doc, body, "row", None);
        div(doc, row, "x", Some("Ada Lovelace"));
        div(doc, row, "y", Some("Grace"));
    };
    let mut doc = page(&css, 300.0, &build);
    let x = |doc: &Document| doc.children(doc.children(doc.body())[0])[0];
    doc.update(at(200.0)).expect("updates");
    assert_as_fresh(&doc, &css, 200.0, &build, rule);
    laid_out(&doc, x(&doc))
}

#[test]
fn a_fitting_flex_item_that_does_not_grow_is_kept_on_a_narrowing() {
    // Given / When / Then: the control for the refusals below
    assert!(
        !narrowed(""),
        "a plain fitting item was laid out again; {FIX}"
    );
}

#[test]
fn a_box_whose_answer_may_follow_its_parents_width_is_laid_out_again() {
    // Given / When / Then: each is refused by `width_free::eligible`
    for rule in [
        ".x { padding-left: 5% }",
        ".x { margin-left: 2% }",
        ".x { display: flex; flex-wrap: wrap }",
        ".x { position: absolute; left: 10%; top: 0 }",
        ".x { aspect-ratio: 2 }",
        ".x { position: absolute; left: 0; top: 0; min-width: 60% }",
        ".x { margin-left: auto }",
        ".x { margin-left: -4px }",
    ] {
        assert!(narrowed(rule), "kept under {rule}; {FIX}");
    }
}

#[test]
fn a_box_its_parent_resizes_or_moves_on_a_narrowing_is_laid_out_again() {
    // Given / When / Then: the parent gives each another size or place,
    // so its key differs whether or not `eligible` refuses it (it does,
    // as defence only)
    for rule in [
        ".x { width: 50% }",
        ".x { flex-grow: 1 }",
        ".x { position: absolute; right: 10px; top: 0 }",
        ".x { overflow: hidden; width: auto }",
    ] {
        assert!(narrowed(rule), "kept under {rule}; {FIX}");
    }
}

/// A row holding a flex box `.x` of two short texts `.s`, styled by
/// `rule` after the base: laid out at 300 px, then at 200 px.
fn items_narrowed(rule: &str) -> bool {
    let css = format!(
        "body {{ margin: 0 }} .row {{ display: flex; height: 40px }} \
        .x {{ display: flex; font-size: 14px }} .big {{ font-size: 20px }} {rule}"
    );
    let build = |doc: &mut Document, body: NodeId| {
        let row = div(doc, body, "row", None);
        let x = div(doc, row, "x", None);
        div(doc, x, "s", Some("Ada"));
        div(doc, x, "s big", Some("Grace"));
    };
    let mut doc = page(&css, 300.0, &build);
    doc.update(at(200.0)).expect("updates");
    assert_as_fresh(&doc, &css, 200.0, &build, rule);
    laid_out(&doc, doc.children(doc.children(doc.body())[0])[0])
}

#[test]
fn a_flex_box_whose_items_align_by_baseline_is_laid_out_again_on_a_narrowing() {
    // Given / When / Then: Taffy lays baseline-aligned items out at every
    // measure (flexbox.rs calculate_children_base_lines), so
    // `box_width_free` refuses their container; the plain row is the control
    assert!(
        !items_narrowed(""),
        "a plain row of items was laid out again; {FIX}"
    );
    for rule in [
        ".x { align-items: baseline }",
        ".s { align-self: baseline }",
    ] {
        assert!(items_narrowed(rule), "kept under {rule}; {FIX}");
    }
}

/// The fixed-left cell page of `width_free_tests.rs`.
const CELL: &str = "body { margin: 0 } .row { position: relative; height: 40px } \
    .cell { position: absolute; left: 24px; top: 0; height: 40px; display: flex; align-items: center; font-size: 14px } \
    .big { font-size: 18px }";

fn cell_page(doc: &mut Document, body: NodeId) {
    let row = div(doc, body, "row", None);
    div(doc, row, "cell", Some("Ada Lovelace"));
}

fn the_cell(doc: &Document) -> NodeId {
    doc.children(doc.children(doc.body())[0])[0]
}

/// A change made to the page's cell.
type Edit = dyn Fn(&mut Document, NodeId);

#[test]
fn a_kept_cell_whose_text_class_or_font_size_changes_is_laid_out_again() {
    // Given: a cell kept through one narrowing
    let changes: [(&str, &Edit); 2] = [
        ("text", &|doc, cell| {
            let text = doc.children(cell)[0];
            doc.set_text(text, "Ada Lovelace Byron");
        }),
        ("class and font size", &|doc, cell| {
            doc.set_attribute(cell, "class", "cell big");
        }),
    ];
    for (what, change) in changes {
        let mut doc = page(CELL, 300.0, &cell_page);
        doc.update(at(250.0)).expect("updates");
        // When: changed, then narrowed again
        let cell = the_cell(&doc);
        change(&mut doc, cell);
        doc.update(at(200.0)).expect("updates");
        // Then
        let fresh: &dyn Fn(&mut Document, NodeId) = &|doc, body| {
            cell_page(doc, body);
            let cell = doc.children(doc.children(body)[0])[0];
            change(doc, cell);
        };
        assert_as_fresh(&doc, CELL, 200.0, fresh, what);
    }
}
