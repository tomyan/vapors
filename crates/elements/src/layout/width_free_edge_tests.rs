//! Inputs at the edge of the width-free proof: a negative margin, and
//! a flex box first measured for its max-content width.

use vapors_dom::NodeId;

use super::width_free_page::{assert_as_fresh, at, div, page};
use crate::document::Document;

/// A label pulled 50 px left inside an absolutely placed box: its room
/// is the box's width plus 50 px, and its text wraps below that.
const PULLED: &str = "body { margin: 0 } .row { position: relative; height: 80px } \
    .abs { position: absolute; left: 0; top: 0 } .label { margin-left: -50px; font-size: 14px }";

fn pulled_page(doc: &mut Document, body: NodeId) {
    let row = div(doc, body, "row", None);
    let abs = div(doc, row, "abs", None);
    div(doc, abs, "label", Some("Ada Lovelace Byron"));
}

/// The label's width as laid out, unrounded.
fn label_width(doc: &Document) -> f32 {
    let row = doc.children(doc.body())[0];
    let label = doc.children(doc.children(row)[0])[0];
    let slot = doc.boxes.slot_of(label).expect("a box");
    doc.boxes.placed.boxes[slot].layout.size.width
}

#[test]
fn a_label_with_a_negative_margin_is_laid_out_again_once_its_text_must_wrap() {
    // Given: the label's text on one line, 300 px of room
    let mut doc = page(PULLED, 300.0, &pulled_page);
    // When: narrowed so its room (width + 50 px) is 25 px under its text,
    // where its width less 50 px would still fit
    let narrow = (label_width(&doc) - 75.0).floor();
    doc.update(at(narrow)).expect("updates");
    // Then
    assert_as_fresh(&doc, PULLED, narrow, &pulled_page, "a negative margin");
}

/// A flex box sized by its content in a flex row: its row asks it for
/// its max-content width first, then lays it out at a definite one.
const PACKED: &str = "body { margin: 0 } .row { display: flex } .box { display: flex } \
    .part { flex-basis: 0; font-size: 14px }";

fn packed_page(doc: &mut Document, body: NodeId) {
    let row = div(doc, body, "row", None);
    let packed = div(doc, row, "box", None);
    div(doc, packed, "part", Some("Ada Lovelace"));
    div(doc, packed, "part", Some("Grace Hopper"));
}

#[test]
fn a_flex_box_measured_for_its_max_content_answers_as_fresh_at_each_width() {
    // Given
    let mut doc = page(PACKED, 300.0, &packed_page);
    for width in [200.0, 120.0, 60.0, 300.0] {
        // When
        doc.update(at(width)).expect("updates");
        // Then
        assert_as_fresh(&doc, PACKED, width, &packed_page, &format!("at {width} px"));
    }
}
