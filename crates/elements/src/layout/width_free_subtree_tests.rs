//! Width-free answers through a subtree: a box is width-free only when
//! every box below it is, so no descendant can resolve a length against
//! the space the box is offered, whatever lays it out (`tree_cache.rs`).

use vapors_dom::{Dom, NodeId};

use super::width_free_page::{assert_as_fresh, at, div, page};
use crate::document::Document;

/// An absolutely placed flex column sized by its content, holding an
/// auto-width block with a 50 px box in it: Taffy measures the column's
/// items against the width it offers the column (taffy flexbox.rs, the
/// hypothetical cross size), and the block resolves its child's margin
/// against that.
const COLUMN: &str = "body { margin: 0 } .row { position: relative; height: 40px } \
    .b { position: absolute; left: 0; top: 0; display: flex; flex-direction: column } \
    .mid { height: 20px } .c { width: 50px; height: 10px } .pct { margin-left: 10% }";

fn column_page(class: &'static str) -> impl Fn(&mut Document, NodeId) {
    move |doc, body| {
        let row = div(doc, body, "row", None);
        let column = div(doc, row, "b", None);
        let mid = div(doc, column, "mid", None);
        div(doc, mid, class, None);
    }
}

fn the_c(doc: &Document) -> NodeId {
    let row = doc.children(doc.body())[0];
    doc.children(doc.children(doc.children(row)[0])[0])[0]
}

#[test]
fn a_flex_column_with_a_percentage_margin_below_it_is_laid_out_again() {
    // Given
    let mut doc = page(COLUMN, 400.0, &column_page("c pct"));
    // When
    doc.update(at(200.0)).expect("updates");
    // Then
    assert_as_fresh(
        &doc,
        COLUMN,
        200.0,
        &column_page("c pct"),
        "a grandchild's % margin",
    );
}

#[test]
fn a_descendant_restyled_to_read_the_offered_width_ends_its_ancestors_reuse() {
    // Given: the column kept through a narrowing, nothing below it
    // reading its width
    let mut doc = page(COLUMN, 400.0, &column_page("c"));
    doc.update(at(300.0)).expect("updates");
    assert_as_fresh(&doc, COLUMN, 300.0, &column_page("c"), "before the restyle");
    // When: the grandchild takes a % margin, then the row narrows
    let c = the_c(&doc);
    doc.set_attribute(c, "class", "c pct");
    doc.update(at(300.0)).expect("updates");
    doc.update(at(200.0)).expect("updates");
    // Then
    assert_as_fresh(
        &doc,
        COLUMN,
        200.0,
        &column_page("c pct"),
        "after the restyle",
    );
}

#[test]
fn a_descendant_restyled_to_stop_reading_the_offered_width_answers_as_fresh() {
    // Given: a grandchild with a % margin
    let mut doc = page(COLUMN, 400.0, &column_page("c pct"));
    // When: it loses it, then the row narrows twice
    let c = the_c(&doc);
    doc.set_attribute(c, "class", "c");
    doc.update(at(300.0)).expect("updates");
    doc.update(at(200.0)).expect("updates");
    // Then
    assert_as_fresh(&doc, COLUMN, 200.0, &column_page("c"), "after the restyle");
}
