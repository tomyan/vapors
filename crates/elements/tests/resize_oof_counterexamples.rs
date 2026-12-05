//! The two documents the second review of #674 gave against the
//! max-content probe (docs/plans/resize-keeps-styles.md, 7.5). Written
//! from the review when the pull request was closed: a record of the
//! counterexamples, in the form a later attempt would start from. The
//! test is ignored, since the branch it is on is closed and holds the
//! rule it breaks; `cargo nextest run --run-ignored only` runs it.

use crate::support;

use support::oof_page::{Made, made};

/// A wrapping flex row answers the probe's width while wrapped: Taffy
/// sums flex bases at a definite width (100 + 100, two lines, the
/// longest 100, plus 40 of padding: 140) and content contributions at
/// max-content (0 + 100 + 40: 140).
#[test]
#[ignore = "the counterexample to the rule on this closed branch (#674): expected to fail here"]
fn a_wrapped_row_with_a_flex_basis_over_its_content_is_one_line_with_room() {
    // Given: first shown with 160 px available
    let css = ".cell { flex-wrap: wrap; height: auto; padding: 0 20px; } \
        .part:first-child { flex: 0 1 100px; width: auto; } \
        .part:last-child { width: 100px; }";
    let made_of = Made {
        rows: 2,
        css,
        text: None,
    };
    let page = made(made_of, 168.0);

    // When, Then: Taffy asked plainly gives one line, 240 px wide
    page.laid_out_at(400.0);
    page.assert_fresh_at(400.0, "widened from 168");
}

// The second document needs a page `oof_page.rs` does not build: an
// absolute column flex box of auto height holding `.a { width: 300px;
// height: 20px }` and a stretched `.b { display: flex }` whose two
// children are `flex: 1 1 0px`, one with text of two 100 px words and
// one with text 50 px wide. Taffy measures `.b` at the available
// width, so the box is 300 px wide at 320 and at 420 available, with
// two lines of text at 320 and one at 420: its width equals the
// probe's at both, and its height differs.
