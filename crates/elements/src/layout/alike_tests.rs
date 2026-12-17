//! Which boxes take the layout of a box alike, read from how many boxes
//! were laid out, and what an update after finds. Every update here is
//! held to a fresh Taffy layout by the debug build (`layout_check.rs`).

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use super::MOST_BOXES;
use crate::document::Document;
use crate::layout::BoxRect;
use crate::layout::lane_page::{VIEWPORT, element};
use crate::update::Viewport;

/// Rows of 52 px whose one cell is hoisted by the row and holds a pill.
pub(super) const CSS: &str = "body { margin: 0; font-size: 14px; } .row { position: relative; height: 52px; } \
     .cell { position: absolute; left: 10px; top: 0; height: 51px; display: flex; \
             align-items: center; } \
     .pill { height: 22px; padding: 0 10px; display: flex; align-items: center; } \
     .wide { padding: 0 30px; } .up { position: relative; } \
     .dot { position: absolute; left: 3px; top: 4px; width: 5px; height: 6px; } \
     .card { width: 50%; display: flex; flex-direction: column; } .thin { width: 60px; } \
     .inset { margin-left: 30px; } .spot { width: 7px; height: 8px; } .line { display: flex; } \
     .large { font-size: 20px; } \
     .slim { position: absolute; left: 10px; width: 30px; height: 51px; display: flex; }";

/// The boxes of a row: itself, the cell, the pill and its text.
pub(super) const ROW: usize = 4;

/// A list of rows: enough that the list's lane frames them by its count,
/// so a row's one-child boxes hold no lane.
pub(super) struct List {
    pub(super) doc: Document,
    rows: Vec<NodeId>,
    pub(super) pills: Vec<NodeId>,
}

impl List {
    /// Where the pill of row `at` was painted.
    pub(super) fn pill(&self, at: usize) -> BoxRect {
        let painted = self.doc.painted.as_ref().expect("painted");
        painted.border_box(self.pills[at]).expect("a box")
    }
}

pub(super) fn list_of(rows: usize, fill: impl Fn(&mut Document, NodeId, usize) -> NodeId) -> List {
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let list = element(&mut doc, body, "list", None);
    let (rows, pills): (Vec<NodeId>, Vec<NodeId>) = (0..rows)
        .map(|at| {
            let row = element(&mut doc, list, "row", None);
            (row, fill(&mut doc, row, at))
        })
        .unzip();
    doc.add_stylesheet("page.css", CSS).expect("parses");
    doc.update(VIEWPORT).expect("updates");
    List { doc, rows, pills }
}

/// `class` in a cell of `row`, holding `text`.
pub(super) fn pill(doc: &mut Document, row: NodeId, class: &str, text: &str) -> NodeId {
    let cell = element(doc, row, "cell", None);
    element(doc, cell, class, Some(text))
}

fn laid_out(list: &List) -> usize {
    list.doc.boxes_laid_out()
}

/// How many more boxes 80 rows have laid out than 40 do.
pub(super) fn forty_more(fill: impl Fn(&mut Document, NodeId, usize) -> NodeId + Copy) -> usize {
    laid_out(&list_of(80, fill)) - laid_out(&list_of(40, fill))
}

#[test]
fn rows_alike_are_laid_out_once() {
    // Given, When: 40 more rows, each with the same pill
    let more = forty_more(|doc, row, _| pill(doc, row, "pill", "Refunded"));

    // Then: no box of them was laid out
    assert_eq!(more, 0);
}

#[test]
fn a_cell_alike_is_taken_in_a_row_that_is_not() {
    // Given: every row holds a pill alike and a text of its own length,
    // so of its own measure
    let both = |doc: &mut Document, row: NodeId, at: usize| {
        pill(doc, row, "pill", &own_length(at));
        pill(doc, row, "pill", "Refunded")
    };
    let own = |doc: &mut Document, row: NodeId, at: usize| pill(doc, row, "pill", &own_length(at));

    // When, Then: the pill alike costs no more layouts, but the row's own
    assert_eq!(forty_more(both), forty_more(own));
    assert!(forty_more(own) >= 40 * ROW);
}

/// A text of `at` + 1 letters: of a length, and so a measure, no other
/// row's has.
fn own_length(at: usize) -> String {
    "o".repeat(at + 1)
}

#[test]
fn a_pill_styled_otherwise_is_laid_out_itself() {
    // Given: the same text, one row in two with a wider padding, which
    // the hash does not read
    let list = list_of(40, |doc, row, at| {
        pill(doc, row, ["pill", "pill wide"][at % 2], "Refunded")
    });

    // Then
    assert_eq!(list.pill(1).width, list.pill(0).width + 40.0);
    assert_eq!(list.pill(39).width, list.pill(38).width + 40.0);
}

#[test]
fn a_hoisted_box_is_placed_in_its_own_rows() {
    // Given, When: each pill is the containing block of a dot
    let list = list_of(40, |doc, row, _| {
        let pill = pill(doc, row, "pill up", "Refunded");
        element(doc, pill, "dot", None)
    });

    // Then: every dot is in its own row
    for row in 1..40u8 {
        let down = f32::from(row) * 52.0;
        assert_eq!(
            list.pill(usize::from(row)).y,
            list.pill(0).y + down,
            "row {row}"
        );
    }
}

#[test]
fn a_box_hoisted_from_above_the_subtree_is_not_taken() {
    // Given: the dot's containing block is the row, not the block it is
    // in, so the block's answer names the dot's own slot
    let list = list_of(40, |doc, row, at| {
        element(doc, row, "own", Some(&format!("{at}")));
        let block = element(doc, row, "block", None);
        element(doc, block, "dot", None)
    });

    // Then
    for row in 1..40u8 {
        let down = f32::from(row) * 52.0;
        assert_eq!(
            list.pill(usize::from(row)).y,
            list.pill(0).y + down,
            "row {row}"
        );
    }
}

#[test]
fn a_box_alike_asked_at_another_width_is_laid_out_for_it() {
    // Given: cards of half their row alike, in rows of two widths
    let list = list_of(40, |doc, row, at| {
        let holder = element(doc, row, ["full", "thin"][at % 2], None);
        element(doc, holder, "card", Some("alike"))
    });

    // Then
    let width = |at: usize| list.pill(at).width;
    assert_eq!((width(0), width(1)), (150.0, 30.0));
    assert_eq!((width(38), width(39)), (150.0, 30.0));
}

#[test]
fn a_row_that_took_its_layout_is_laid_out_again_when_it_changes() {
    // Given
    let mut list = list_of(40, |doc, row, _| pill(doc, row, "pill", "Refunded"));
    let before = list.pill(20).width;

    // When: one row's pill widens, then the first row goes, then the
    // window narrows
    list.doc.set_attribute(list.pills[20], "class", "pill wide");
    list.doc.update(VIEWPORT).expect("updates");
    let after = list.pill(20).width;
    list.doc.remove(list.rows[0]);
    list.doc.update(VIEWPORT).expect("updates");
    let narrow = Viewport {
        width: 250.0,
        ..VIEWPORT
    };
    list.doc.update(narrow).expect("updates");

    // Then: it alone has its new width (the debug check holds the rest)
    assert_eq!(after, before + 40.0);
    assert_eq!(list.pill(20).width, after);
    assert_eq!(list.pill(21).width, before);
}

#[test]
fn a_subtree_of_more_boxes_than_the_bound_is_laid_out_itself() {
    // Given: a row of exactly the bound, and one of a box more; a leaf
    // each, so nothing in the row can be taken but the row
    let leaves = |count: usize| {
        move |doc: &mut Document, row: NodeId, _: usize| {
            (0..count)
                .map(|_| element(doc, row, "leaf", None))
                .last()
                .expect("a leaf")
        }
    };

    // When, Then
    assert_eq!(forty_more(leaves(MOST_BOXES - 1)), 0);
    assert!(forty_more(leaves(MOST_BOXES)) >= 40);
}

#[test]
fn a_box_come_into_flow_in_blocks_alike_is_placed_in_its_own_block() {
    // Given: each row hoists a dot out of a block 30 px from its left
    let mut list = list_of(40, |doc, row, _| {
        let block = element(doc, row, "inset", None);
        element(doc, block, "dot", None)
    });
    assert_eq!(list.pill(21).x, 3.0);

    // When: two rows' dots come into flow in one update, so their blocks
    // are laid out again and not built again, the second one alike
    for row in [20, 21] {
        list.doc.set_attribute(list.pills[row], "class", "spot");
    }
    list.doc.update(VIEWPORT).expect("updates");

    // Then: each is placed in its block
    for row in [20u8, 21] {
        let at = list.pill(usize::from(row));
        assert_eq!((at.x, at.y), (30.0, f32::from(row) * 52.0), "row {row}");
    }
}

#[path = "alike_asks_tests.rs"]
mod asks;

#[path = "alike_same_tests.rs"]
mod same;

#[path = "alike_text_tests.rs"]
mod text;
