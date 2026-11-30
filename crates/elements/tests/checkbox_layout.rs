//! A checkbox's box (3-E3b): Chromium's 13 x 13 px with its margins,
//! stretched across a flex line as Chromium's is. Its tick is
//! `checkbox_tick.rs`'s.

use crate::support;

use support::{document, element, viewport};
use vapors_dom::Dom;
use vapors_elements::Document;

/// A document with one checkbox in a flex row of `height`.
fn row(height: &str, checked: bool, style: &str) -> (Document, vapors_dom::NodeId) {
    let mut doc = document();
    let body = doc.body();
    let input = element(&mut doc, body, "input", "");
    doc.set_attribute(input, "type", "checkbox");
    if checked {
        doc.set_attribute(input, "checked", "");
    }
    doc.add_stylesheet(
        "app.css",
        &format!("body {{ margin: 0; display: flex; height: {height}; }} {style}"),
    )
    .expect("parses");
    (doc, input)
}

#[test]
fn a_checkbox_without_a_size_is_chromiums_13_by_13_with_its_margins() {
    // Given: a row as tall as the checkbox, so nothing stretches
    let (mut doc, input) = row("19px", false, "");

    // When
    let painted = doc.update(viewport(100.0, 100.0)).expect("updates");

    // Then: the natural size and the UA border make 13; margins 3 3 3 4
    let r = painted.border_box(input).expect("a box");
    assert_eq!((r.x, r.y, r.width, r.height), (4.0, 3.0, 13.0, 13.0));
}

#[test]
fn a_checkbox_stretches_across_a_flex_line_as_chromiums_does() {
    // Given: a 40 px row (`fixtures/checkbox.boxes.json`)
    let (mut doc, input) = row("40px", false, "");

    // When
    let painted = doc.update(viewport(100.0, 100.0)).expect("updates");

    // Then
    let r = painted.border_box(input).expect("a box");
    assert_eq!((r.width, r.height), (13.0, 34.0));
}
