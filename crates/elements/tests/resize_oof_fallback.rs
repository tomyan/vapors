//! Where an absolutely positioned cell is laid out again on a width
//! change, as before slice 2 (docs/plans/resize-keeps-styles.md): its
//! style or a descendant's holds a percentage, its insets do not fix
//! one edge in px, it has a size of its own to keep in proportion, it is
//! in the flow, or it does not fit the row at one of the two widths. Each case is held
//! against a fresh update's result, and the count shows the cell was
//! asked as Taffy asks it: more than the row laid out per row.
#![allow(clippy::float_cmp)] // whole pixels, compared exactly

use crate::support;

use support::oof_page::{Made, laid_out_per_row, made};

/// A first width and two changes; the second is counted, since the
/// first asks a cell the rule covers for its max-content width.
const WIDER: [f32; 3] = [400.0, 500.0, 600.0];

#[test]
fn a_cell_whose_own_style_reads_the_rows_width_is_laid_out_again() {
    let cases = [
        ("a percentage width", ".cell { width: 50%; }"),
        ("a percentage max-width", ".cell { max-width: 50%; }"),
        ("a percentage min-width", ".cell { min-width: 5%; }"),
        ("a percentage padding", ".cell { padding-left: 10%; }"),
        ("a percentage margin", ".cell { margin-left: 5%; }"),
        ("a calc width", ".cell { width: calc(50% - 10px); }"),
    ];
    for (case, css) in cases {
        // Given, When
        let per_row = laid_out_per_row(css, None, &WIDER);

        // Then
        assert!(per_row > 1, "{case}: {per_row} laid out per row");
    }
}

#[test]
fn a_cell_whose_insets_do_not_fix_one_edge_in_px_is_laid_out_again() {
    let cases = [
        ("a percentage left", ".cell { left: 10%; }"),
        ("a percentage right", ".cell { left: auto; right: 10%; }"),
        ("left and right", ".cell { left: 8px; right: 8px; }"),
        ("neither, its static place", ".cell { left: auto; }"),
        ("a calc left", ".cell { left: calc(10% + 2px); }"),
    ];
    for (case, css) in cases {
        // Given, When
        let per_row = laid_out_per_row(css, None, &WIDER);

        // Then
        assert!(per_row > 1, "{case}: {per_row} laid out per row");
    }
}

#[test]
fn a_cell_in_the_flow_is_laid_out_again() {
    // Given, When: a flex item moved 4 px by `left`, its row the flex
    // container; its parent asks it, not Taffy's out-of-flow layout
    let css = ".row { display: flex; } .cell { position: relative; left: 4px; }";
    let per_row = laid_out_per_row(css, None, &WIDER);

    // Then
    assert!(per_row > 1, "{per_row} laid out per row");
}

#[test]
fn a_cell_with_an_aspect_ratio_is_laid_out_again() {
    // Given, When
    let per_row = laid_out_per_row(".cell { aspect-ratio: 4 / 1; }", None, &WIDER);

    // Then
    assert!(per_row > 1, "{per_row} laid out per row");
}

#[test]
fn a_cell_with_a_descendant_that_holds_a_percentage_is_laid_out_again() {
    let cases = [
        ("a part's width", ".part { width: 50%; }"),
        ("a part's padding", ".part { padding-left: 10%; }"),
        ("a part's flex-basis", ".part { flex: 0 0 40%; }"),
    ];
    for (case, css) in cases {
        // Given, When
        let per_row = laid_out_per_row(css, None, &WIDER);

        // Then
        assert!(per_row > 1, "{case}: {per_row} laid out per row");
    }
}

#[test]
fn a_cell_that_does_not_fit_the_narrower_row_wraps_as_a_fresh_layout_does() {
    // Given: 60 px of parts that wrap, 8 px from the left of a 400 px row
    let css = ".cell { flex-wrap: wrap; height: auto; }";
    let page = made(
        Made {
            rows: 3,
            css,
            text: None,
        },
        400.0,
    );
    assert_eq!(page.rect(page.cells[0]), [8.0, 0.0, 60.0, 10.0]);

    // When: the row is 48 px, 40 px of it right of the cell's left edge
    page.laid_out_at(48.0);

    // Then: one part a line
    assert_eq!(page.rect(page.cells[0]), [8.0, 0.0, 40.0, 20.0]);
    assert_eq!(page.rect(page.parts[1]), [8.0, 10.0, 30.0, 10.0]);
    page.assert_fresh_at(48.0, "narrower than the parts");
    assert!(laid_out_per_row(css, None, &[400.0, 50.0, 48.0]) > 1);
}

#[test]
fn a_cell_that_wrapped_is_laid_out_again_when_the_row_has_room() {
    // Given: wrapped at 60 px and at 48 px
    let css = ".cell { flex-wrap: wrap; height: auto; }";

    // When, Then: what it answered wrapped is no evidence at 400 px
    assert!(laid_out_per_row(css, None, &[60.0, 48.0, 400.0]) > 1);
}

#[test]
fn what_a_cell_answered_without_room_is_no_evidence_when_the_row_has_room() {
    // Given: 60 px of parts that do not wrap, in 32 px and then 36 px:
    // the cell answered its max-content width both times, without room
    let widths = [40.0, 44.0, 400.0, 500.0];

    // When, Then: at 400 px it is asked as Taffy asks it, with no
    // record to hold against its max-content width, so that width is
    // first asked for at 500 px: the row and the cell
    assert_eq!(laid_out_per_row("", None, &widths[..3]), 2);
    assert_eq!(laid_out_per_row("", None, &widths), 2);
}

#[test]
fn a_cell_narrowed_below_its_parts_and_widened_again_is_as_fresh_each_time() {
    // Given
    let css = ".cell { flex-wrap: wrap; height: auto; }";
    let page = made(
        Made {
            rows: 3,
            css,
            text: Some("a customer's name, which wraps"),
        },
        400.0,
    );

    // When, Then: each width follows the one 100 px wider on a kept
    // document; the comparison forgets what the document kept
    for width in [600.0, 48.0, 90.0, 400.0, 70.0, 601.0] {
        page.laid_out_at(width);
        page.assert_fresh_at(width, &format!("at {width}"));
        page.laid_out_at(width + 100.0);
    }
}

#[test]
fn text_that_no_longer_fits_wraps_as_a_fresh_layout_does() {
    // Given: a cell of text alone would be wider than a 100 px row
    let css = ".cell { display: block; height: auto; } .part { display: none; }";
    let words = Some("several words that take more than one line in a narrow row");
    let page = made(
        Made {
            rows: 2,
            css,
            text: words,
        },
        800.0,
    );
    let one_line = page.rect(page.cells[0])[3];

    // When
    page.laid_out_at(100.0);

    // Then
    assert!(page.rect(page.cells[0])[3] > one_line);
    page.assert_fresh_at(100.0, "narrower than the text");
}
