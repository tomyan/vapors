//! A rebuilt box whose old answers are width-free is settled in
//! isolation (`isolated.rs`): its old answer is read under the
//! width-free key, as `tree_width_free.rs` stored it.

use vapors_dom::{Dom, NodeId};

use super::width_free_page::{FIX, assert_as_fresh, at, div, page};
use crate::document::Document;

/// Rows 120 px wide in a block body: each stored width-free on first
/// layout, and kept through a narrowing.
const ROWS: &str = "body { margin: 0 } .row { display: block; width: 120px; height: 24px }";

fn rows_page(middle: &'static str) -> impl Fn(&mut Document, NodeId) {
    move |doc, body| {
        for text in ["Row 0: 00000", middle, "Row 2: 00000"] {
            div(doc, body, "row", Some(text));
        }
    }
}

/// The owner counts (isolated, resized, uncompared) after the middle
/// row's text changes to one of the same length at `width`, the page
/// first laid out at 300 px.
fn edited_at(width: f32) -> (Document, (usize, usize, usize)) {
    let mut doc = page(ROWS, 300.0, &rows_page("Row 1: 00007"));
    doc.update(at(width)).expect("updates");
    let row = doc.children(doc.body())[1];
    let text = doc.children(row)[0];
    doc.set_text(text, "Row 1: 99999");
    doc.update(at(width)).expect("updates");
    let counts = doc.update_counts();
    let owners = (
        counts.owners_isolated,
        counts.owners_resized,
        counts.owners_uncompared,
    );
    (doc, owners)
}

#[test]
fn a_rebuilt_row_whose_old_answer_is_width_free_is_settled_in_isolation() {
    for (what, width) in [("at the first width", 300.0), ("after a narrowing", 250.0)] {
        // Given / When
        let (doc, owners) = edited_at(width);
        // Then: the old answer is found under the width-free key
        assert_eq!(
            owners,
            (1, 0, 0),
            "{what}: the rebuilt row was not settled in isolation, (isolated, resized, uncompared) {owners:?}; \
             isolated.rs must read a width-free old answer; {FIX}"
        );
        assert_as_fresh(&doc, ROWS, width, &rows_page("Row 1: 99999"), what);
    }
}
