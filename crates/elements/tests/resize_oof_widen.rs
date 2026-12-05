//! An absolutely positioned cell first shown in a row too narrow for
//! it, then widened (the review of #674): what it answered while
//! wrapped is narrower than the width it was given, and is no evidence
//! of what it answers with room. Each page starts narrow, so the
//! wrapped answer is the first the cell records.
#![allow(clippy::float_cmp)] // whole pixels, compared exactly

use crate::support;

use support::oof_page::{Made, OofPage, made};

const WORDS: &str = "several words that take more than one line in a narrow row";

/// A page of 2 rows first shown 100 px wide.
fn narrow(css: &str, text: Option<&str>) -> OofPage {
    let rows = 2;
    made(Made { rows, css, text }, 100.0)
}

#[test]
fn a_block_cell_of_wrapped_text_is_one_line_when_its_row_has_room() {
    // Given: the text wraps in 92 px, its widest line under that
    let css = ".cell { display: block; height: auto; } .part { display: none; }";
    let page = narrow(css, Some(WORDS));
    let wrapped = page.rect(page.cells[0]);
    assert!(wrapped[2] <= 92.0, "{wrapped:?}");

    // When
    page.laid_out_at(800.0);

    // Then
    let widened = page.rect(page.cells[0]);
    assert!(widened[3] < wrapped[3], "{widened:?} against {wrapped:?}");
    page.assert_fresh_at(800.0, "widened from 100");
}

#[test]
fn a_wrapped_flex_cell_with_padding_is_one_line_when_its_row_has_room() {
    // Given: 52 px inside 20 px of padding each side; one 30 px part a
    // line, and the cell its longest line and padding wide
    let css = ".cell { flex-wrap: wrap; height: auto; padding: 0 20px; }";
    let page = narrow(css, None);
    assert_eq!(page.rect(page.cells[0]), [8.0, 0.0, 70.0, 20.0]);

    // When
    page.laid_out_at(400.0);

    // Then: both parts on one line
    assert_eq!(page.rect(page.cells[0]), [8.0, 0.0, 100.0, 10.0]);
    page.assert_fresh_at(400.0, "widened from 100");
}

#[test]
fn a_column_cell_of_wrapped_text_is_one_line_when_its_row_has_room() {
    // Given
    let css = ".cell { flex-direction: column; height: auto; } .part { display: none; }";
    let page = narrow(css, Some(WORDS));
    let wrapped = page.rect(page.cells[0]);

    // When
    page.laid_out_at(800.0);

    // Then
    let widened = page.rect(page.cells[0]);
    assert!(widened[3] < wrapped[3], "{widened:?} against {wrapped:?}");
    page.assert_fresh_at(800.0, "widened from 100");
}

#[test]
fn a_cell_widened_step_by_step_from_narrow_is_as_fresh_at_each_width() {
    // Given
    let css = ".cell { display: block; height: auto; } .part { display: none; }";
    let pages = || narrow(css, Some(WORDS));

    // When, Then: every prefix of the drag on a document of its own,
    // since the comparison forgets what the document kept
    let widths = [140.0, 200.0, 320.0, 500.0, 800.0];
    for last in 1..=widths.len() {
        let page = pages();
        for width in &widths[..last - 1] {
            page.laid_out_at(*width);
        }
        page.assert_fresh_at(widths[last - 1], &format!("after {:?}", &widths[..last]));
    }
}
