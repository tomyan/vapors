//! The reduced WPT baseline row (`baseline_row_wpt_tests.rs`) resized
//! through its exact fit, one f32 step at a time, down and back up,
//! before an edit and after the edit is restored. Each width is compared
//! to an unhinted fresh document and for whether the update reused the
//! row. There are no Chromium values for these widths: the headless
//! frame lays out at whole pixels.
use super::tests::boxes;
use super::wpt_tests::{LONG, Pair, SHORT, assert_fresh};

/// The widths around the exact fit, down through it and back up, and
/// whether the row is reused at each. The proof asks for strictly more
/// than the fit rounded up one f32 step, so one step above the fit goes
/// through Taffy and two steps above is the narrowest reuse. Coming
/// back up, the first width that fits is laid out by Taffy to prove it.
fn around(fit: f32) -> [(f32, bool); 9] {
    let above = fit.next_up();
    let wide = above.next_up();
    [
        (300., true),
        (wide, true),
        (above, false),
        (fit, false),
        (fit.next_down(), false),
        (fit, false),
        (above, false),
        (wide, false),
        (300., true),
    ]
}

/// From a row laid out at 300 by Taffy: a resize to 299, then `around`.
fn assert_exact_fit_steps(pair: &mut Pair, state: &str) {
    let laid = boxes(&pair.hinted.0, pair.hinted.1);
    let fit = laid[2].location.x + laid[2].size.width;
    assert!(pair.step(SHORT, 299.), "{state}: reused at 299");
    for (index, (width, expect_reuse)) in around(fit).into_iter().enumerate() {
        let step = format!("{state} step {index}: width {width} around fit {fit}");
        // When
        let reused = pair.step(SHORT, width);
        // Then
        assert_eq!(reused, expect_reuse, "{step}: reused in this update");
        assert_fresh(&pair.hinted.0, pair.hinted.1, SHORT, width, &step);
    }
}

#[test]
fn the_row_crosses_its_exact_fit_in_both_directions_before_and_after_the_edit() {
    // Given: a row that has crossed its fit and come back
    let mut pair = Pair::new();
    assert_exact_fit_steps(&mut pair, "original");
    // When: edited to text that wraps, then restored
    assert!(!pair.step(LONG, 300.), "the edited row is not reused");
    assert_fresh(&pair.hinted.0, pair.hinted.1, LONG, 300., "edited");
    assert!(!pair.step(SHORT, 300.), "Taffy proves the restored fit");
    // Then
    assert_exact_fit_steps(&mut pair, "restored");
}
