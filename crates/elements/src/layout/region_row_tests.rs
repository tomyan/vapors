//! The row program (`region_row.rs`): a region whose root is a flex row
//! of text items is answered with no nested tree, and lays out, paints
//! and hits as with regions off; a root or ask outside its form is left
//! to the nested tree, counted by reason.

use vapors_dom::NodeId;
use vapors_text::FontSystem;

use crate::document::Document;
use crate::layout::lane_page::element;
use crate::layout::region::nested::NestedCounts;
use crate::layout::region::parity::assert_as_off;
use crate::update::Viewport;

/// Where a failure here points, and how to rerun it.
pub(super) const FIX: &str = "a region root that is a single-line flex row of text items is answered by the row program \
    (layout/region_row.rs), any other by the nested tree (layout/region_nested.rs); \
    reproduce: cargo nextest run -p vapors-elements layout::region::row_tests";

pub(super) const VIEWPORT: Viewport = Viewport {
    width: 600.0,
    height: 400.0,
    scale: 1.0,
};

/// Rows of two absolute flex cells, as a list row's number and amount
/// cells are: one sized by its text, one 120 px wide with its text at
/// the end. `.tight` is narrower than any amount; `.padded` items carry
/// padding; `.pair` holds two items with a gap. `.pill` is a list row's
/// status pill: a flex item of a definite height with padding, rounded,
/// its one text centred across it; the classes after it take it out of
/// that shape one way each. `.badge` is a list row's avatar: a rounded
/// flex item of a definite size, its one text centred both ways.
const CSS: &str = "body { margin: 0 } .row { position: relative; height: 52px } \
    .cell { position: absolute; top: 0; height: 51px; display: flex; align-items: center; font-size: 14px } \
    .number { left: 24px } .amount { left: 300px; width: 120px; justify-content: flex-end; font-weight: 600 } \
    .tight { left: 300px; width: 8px } .pair { left: 24px; gap: 12px } .top { align-items: flex-start } \
    .stretch { align-items: stretch } .centre { left: 300px; width: 200px; justify-content: center } \
    .padded { padding: 2px } .dot { width: 6px; height: 6px } .bar { display: flex } \
    .grow { position: static; flex: 1; justify-content: center } \
    .pill { height: 22px; padding: 0 10px; border-radius: 11px; display: flex; align-items: center; \
        font-size: 12px; background-color: #446 } \
    .vpad { padding: 3px 10px } .content { box-sizing: content-box } .short { height: 10px } \
    .starts { align-items: flex-start } .ends { justify-content: flex-end } .bordered { border: 1px solid #000 } \
    .auto { height: auto } .wraps { flex-wrap: wrap } .big { font-size: 17px } .square { border-radius: 0 } .low { height: 8px } \
    .badge { flex: none; width: 28px; height: 28px; border-radius: 14px; font-size: 11px; display: flex; \
    align-items: center; justify-content: center; background-color: #4f46e5 } .tall { font-size: 40px } \
    .start { justify-content: flex-start } .bare { padding: 0 }";

/// A hinted cell of class `class` under `row`, holding an item of class
/// `item` for each of `texts`, and a 6 px `.dot` with no text for each
/// empty one.
pub(super) fn cell(
    doc: &mut Document,
    row: NodeId,
    class: &str,
    item: &str,
    texts: &[&str],
) -> NodeId {
    let cell = element(doc, row, &format!("cell {class}"), None);
    doc.arena
        .get_mut(cell, "hint")
        .element_mut()
        .expect("an element")
        .region_hint = true;
    for text in texts {
        if text.is_empty() {
            element(doc, cell, "dot", None);
        } else {
            element(doc, cell, item, Some(text));
        }
    }
    cell
}

/// A page of `rows` rows, each given its cells by `cells` (the page, the
/// row, the row's index).
pub(super) fn page(rows: usize, cells: impl Fn(&mut Document, NodeId, usize)) -> Document {
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    for at in 0..rows {
        let row = element(&mut doc, body, "row", None);
        cells(&mut doc, row, at);
    }
    doc.add_stylesheet("page.css", CSS).expect("parses");
    doc
}

/// A number cell and an amount cell, their texts different in every row
/// so that no root takes an alike root's record.
pub(super) fn number_and_amount(doc: &mut Document, row: NodeId, at: usize) {
    cell(
        doc,
        row,
        "number",
        "label",
        &[&format!("#{}", 1000 + at * 37)],
    );
    cell(
        doc,
        row,
        "amount",
        "label",
        &[&format!("£{}.{:02}", at * 913 + 7, at % 100)],
    );
}

/// The page with regions off and on, updated at each of `widths`, the
/// two compared after every update; the counts of the last update with
/// regions on, and how many records stand.
pub(super) fn counts_as_off(
    rows: usize,
    widths: &[f32],
    cells: impl Fn(&mut Document, NodeId, usize) + Copy,
) -> (NestedCounts, usize) {
    let [mut off, mut on] = [true, false].map(|regions_off| {
        let mut doc = page(rows, cells);
        doc.boxes.regions_off = regions_off;
        doc
    });
    for &width in widths {
        for doc in [&mut off, &mut on] {
            doc.update(Viewport { width, ..VIEWPORT }).expect("updates");
        }
        assert_as_off(&off, &on, &format!("{width} px wide; {FIX}"));
    }
    (on.boxes.region_counts, on.boxes.regions.records().count())
}

#[test]
fn text_cells_are_answered_by_the_row_program_and_lay_out_as_with_regions_off() {
    // Given / When
    let (counts, records) = counts_as_off(6, &[600.0], number_and_amount);

    // Then
    assert_eq!(records, 12, "every cell stands as a region; {FIX}");
    assert!(counts.programs >= 12, "{counts:?}; {FIX}");
    assert_eq!(
        (counts.programs, counts.left_form, counts.left_ask),
        (counts.evaluations, 0, 0),
        "every ask of a text cell is the row program's: {counts:?}; {FIX}"
    );
}

#[test]
fn rows_of_several_items_with_each_alignment_lay_out_as_with_regions_off() {
    // Given / When: two texts and a sized box with a gap, centred, at
    // the top and stretched; a row centred along its main axis
    let (counts, records) = counts_as_off(3, &[600.0, 280.0], |doc, row, at| {
        let class = ["pair", "pair top", "pair stretch"][at];
        cell(
            doc,
            row,
            class,
            "label",
            &["first", "", "second and longer"],
        );
        cell(doc, row, "centre", "label", &["in the middle"]);
    });

    // Then
    assert_eq!(records, 6, "every cell stands as a region; {FIX}");
    assert_eq!(
        (counts.programs, counts.left_form, counts.left_ask),
        (counts.evaluations, 0, 0),
        "{counts:?}; {FIX}"
    );
    // at 280 px the cells that still fit are answered width-free and
    // not asked (`width_free.rs`); the 200 px cell from 300 is
    assert!(counts.programs >= 3, "{counts:?}; {FIX}");
}

#[test]
fn a_sized_item_with_no_text_is_placed_by_the_row_program() {
    // Given / When
    let (counts, records) = counts_as_off(2, &[600.0], |doc, row, at| {
        cell(doc, row, "pair", "label", &["", ""]);
        cell(doc, row, "amount", "label", &[&format!("{at}")]);
    });

    // Then
    assert_eq!(records, 4, "{FIX}");
    assert_eq!(counts.programs, counts.evaluations, "{counts:?}; {FIX}");
}

#[test]
fn a_row_narrower_than_its_text_is_left_to_the_nested_tree() {
    // Given / When: an 8 px cell, whose item Taffy shrinks
    let (counts, records) = counts_as_off(2, &[600.0], |doc, row, at| {
        cell(
            doc,
            row,
            "tight",
            "label",
            &[&format!("too wide for the cell {at}")],
        );
    });

    // Then
    assert_eq!(records, 2, "{FIX}");
    assert!(counts.left_ask >= 2, "{counts:?}; {FIX}");
    assert_eq!(counts.left_form, 0, "{counts:?}; {FIX}");
}

#[test]
fn an_item_with_padding_is_left_to_the_nested_tree() {
    // Given / When
    let (counts, records) = counts_as_off(2, &[600.0], |doc, row, at| {
        cell(
            doc,
            row,
            "number",
            "label padded",
            &[&format!("padded {at}")],
        );
    });

    // Then
    assert_eq!(records, 2, "{FIX}");
    assert_eq!(counts.programs, 0, "{counts:?}; {FIX}");
    assert!(counts.left_form >= 2, "{counts:?}; {FIX}");
}
