//! Hover-fill receipts after cells were spliced in after a previous
//! layer (`order_splice_previous.rs`). The inserting update's own
//! receipt certifies nothing whether the order was spliced or walked (a
//! shape change is never an in-place repaint, `paint_partial::in_place`),
//! so what a splice could get wrong shows in the receipts of the edits
//! that follow: each pointer move between the inserted cells reports
//! the same fills as on the same page whose order was made afresh after
//! the insert.

use crate::support;

use support::after_layer_page::after_layer_page;
use support::splice_page::updated;
use vapors_dom::Dom;
use vapors_elements::{Document, FillChange};

/// Where the pointer goes after the insert: the first cell, the second,
/// the first again.
const MOVES: [[f32; 2]; 3] = [[10.0, 5.0], [30.0, 5.0], [10.0, 5.0]];

/// The fills each pointer move after the first reports, on a page whose
/// two cells were put in by a splice, or, when `afresh`, whose kept
/// paint was forgotten after the insert.
fn receipts(afresh: bool) -> Vec<Vec<FillChange>> {
    let page = after_layer_page(&["", ""], "");
    let doc = page.rows.doc.clone();
    for cell in page.cells(0, 2, "") {
        // as generated code hints a site whose `:hover` changes its fill
        doc.borrow_mut().hint_hover_fill(cell);
    }
    if afresh {
        doc.borrow_mut().forget_kept();
    }
    let counts = updated(&page.rows);
    // (order walks, splices): a forgotten order is made afresh, not spliced
    let expected = if afresh { (1, 0) } else { (0, 1) };
    assert_eq!(
        (counts.order_walks, counts.order_splices),
        expected,
        "afresh {afresh}: the insert's order was not made as meant"
    );
    let mut last = None;
    let mut fills = Vec::new();
    for point in MOVES {
        Document::pointer_moved(&doc, point);
        updated(&page.rows);
        let doc = doc.borrow();
        let painted = doc.painted().expect("painted");
        if let Some(previous) = last {
            let certified = painted.changed_fills(previous).map(<[_]>::to_vec);
            fills.push(certified.unwrap_or_else(|| panic!("the move to {point:?} is certified")));
        }
        last = Some(
            painted
                .paint_epoch()
                .expect("a paint on a hover cell is tracked"),
        );
    }
    fills
}

#[test]
fn pointer_moves_between_spliced_cells_report_the_fills_of_an_order_made_afresh() {
    // Given, When
    let spliced = receipts(false);
    let afresh = receipts(true);

    // Then: each move reports the cell it left and the cell it entered
    assert!(spliced.iter().all(|fills| fills.len() == 2), "{spliced:#?}");
    assert_eq!(spliced, afresh);
}
