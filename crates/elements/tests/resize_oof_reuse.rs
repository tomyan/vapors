//! A width change lays out a row and not the absolutely positioned
//! cell in it, when what the cell was asked before shows that it
//! answers the same (docs/plans/resize-keeps-styles.md, slice 2): its
//! own style reads nothing from its containing block's width, and it
//! was narrower than the width it had and than the width it has now.
//! Each count is taken with the result held against a fresh update's.
#![allow(clippy::float_cmp)] // whole pixels, compared exactly

use crate::support;

use support::oof_page::{Made, laid_out_per_row, made};

const WIDER: (f32, f32) = (400.0, 600.0);

fn page(rows: usize, css: &str) -> support::oof_page::OofPage {
    made(
        Made {
            rows,
            css,
            text: None,
        },
        WIDER.0,
    )
}

#[test]
fn a_width_change_lays_out_the_row_and_not_its_cell() {
    for (step, sizes) in [("wider", WIDER), ("narrower", (400.0, 200.0))] {
        // Given, When
        let per_row = laid_out_per_row("", None, sizes);

        // Then: the row, and neither the cell nor its two parts
        assert_eq!(per_row, 1, "{step}");
    }
}

#[test]
fn a_cell_of_text_is_not_laid_out_while_its_text_fits() {
    // Given, When
    let per_row = laid_out_per_row("", Some("an order"), WIDER);

    // Then
    assert_eq!(per_row, 1);
}

#[test]
fn a_cell_at_a_px_right_moves_with_its_row_and_is_not_laid_out() {
    // Given
    let css = ".cell { left: auto; right: 8px; }";
    let page = page(2, css);
    assert_eq!(page.rect(page.cells[1]), [332.0, 20.0, 60.0, 19.0]);

    // When
    page.laid_out_at(600.0);

    // Then
    assert_eq!(page.rect(page.cells[1]), [532.0, 20.0, 60.0, 19.0]);
    assert_eq!(page.rect(page.parts[3]), [562.0, 20.0, 30.0, 10.0]);
    assert_eq!(laid_out_per_row(css, None, WIDER), 1);
}

#[test]
fn a_cell_of_a_px_width_is_not_laid_out() {
    // Given, When
    let per_row = laid_out_per_row(".cell { width: 100px; }", None, WIDER);

    // Then
    assert_eq!(per_row, 1);
}

#[test]
fn a_fixed_cell_is_not_laid_out_when_the_window_changes_width() {
    // Given, When: the viewport is its containing block
    let per_row = laid_out_per_row(".cell { position: fixed; }", None, WIDER);

    // Then
    assert_eq!(per_row, 1);
}

#[test]
fn every_width_of_a_drag_lays_out_one_box_a_row_more() {
    // Given
    let (few, many) = (page(4, ""), page(12, ""));

    // When, Then: each width on the same documents, so what an earlier
    // width left on a cell would show at a later one
    for width in [450.0, 600.0, 320.0, 610.0, 400.0] {
        let more = many.laid_out_at(width) - few.laid_out_at(width);
        assert_eq!(more, 8, "at {width}");
    }
    many.assert_fresh_at(400.0, "back at the start");
}

#[test]
fn a_part_changed_after_a_kept_width_change_is_laid_out() {
    // Given: a width change that left the cells as they were
    let page = page(3, "");
    page.laid_out_at(600.0);

    // When: the second row's first part grows by 20 px, and the window
    // changes width again
    page.set_class(page.parts[2], "part wide");
    page.laid_out_at(500.0);

    // Then: its cell is 80 px wide, the next part after it
    assert_eq!(page.rect(page.cells[1]), [8.0, 20.0, 80.0, 19.0]);
    assert_eq!(page.rect(page.parts[3]), [58.0, 20.0, 30.0, 10.0]);
    assert_eq!(page.rect(page.cells[2]), [8.0, 40.0, 60.0, 19.0]);
    page.assert_fresh_at(500.0, "a part grown, then narrower");
}
