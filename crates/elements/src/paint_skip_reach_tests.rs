//! Boxes of far rows that paint, or are placed, far past their row are
//! painted; the rows' other boxes are not.

use vapors_dom::NodeId;

use crate::paint_skip_page::{Page, element, shown};

/// The page after `class` children are put in each row shown; how many
/// boxes that update painted.
fn with_children(class: &str) -> (Page, usize) {
    let mut page = shown("row");
    for row in page.shown.clone() {
        let _: NodeId = element(&mut page.doc, row, class);
    }
    let painted = page.painted();
    (page, painted)
}

#[test]
fn a_row_whose_shadow_paints_far_past_it_is_painted() {
    let page = shown("row glow");
    assert!(page.doc.update_counts().boxes_painted >= 50);
    assert!(page.unpainted() > 80, "their cells and texts");
}

#[test]
fn a_row_whose_outline_paints_far_past_it_is_painted() {
    let page = shown("row ring");
    assert!(page.doc.update_counts().boxes_painted >= 50);
    assert!(page.unpainted() > 80, "their cells and texts");
}

#[test]
fn a_child_placed_far_outside_its_row_is_painted() {
    let (page, painted) = with_children("high");
    assert!(painted >= 50, "{painted}");
    // the rows within 1900 px have that overflow in view, so are near
    assert!(page.unpainted() > 90, "{} of 150", page.unpainted());
}

#[test]
fn a_raised_child_inside_its_row_is_left_unpainted_until_near() {
    // Given
    let (mut page, painted) = with_children("raised");
    assert!(painted < 20, "{painted}");
    let before = page.unpainted();

    // When: the debug check holds its place in paint order
    page.scroll_to_row(100.0);

    // Then
    assert!(page.painted() >= 4, "a near row's four boxes");
    assert!(page.unpainted() < before);
}
