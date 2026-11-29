//! A checkbox's tick drawn as a shape (past 256 device px,
//! `checkbox_paint.rs`) is freed from the document's shapes when the box
//! stops drawing it: unchecked, shrunk to the icon route, given no box
//! (`display: none` on it or an ancestor), or no longer a checkbox.

use std::cell::RefCell;
use std::rc::Rc;

use crate::support;

use support::{document, element, viewport};
use vapors_dom::{Dom, NodeId};
use vapors_elements::Document;

const SHEET: &str = "body { margin: 0; } input { display: block; margin: 0; width: 300px; height: 300px; } \
                     input.small { width: 20px; height: 20px; } .gone { display: none; }";

/// A checked 300 px checkbox in a `div`, updated once and its shape
/// changes taken: the document, the `div` and the checkbox.
fn drawn() -> (Rc<RefCell<Document>>, NodeId, NodeId) {
    let mut doc = document();
    let body = doc.body();
    let wrap = element(&mut doc, body, "div", "");
    let input = element(&mut doc, wrap, "input", "");
    doc.set_attribute(input, "type", "checkbox");
    doc.set_attribute(input, "checked", "");
    doc.add_stylesheet("app.css", SHEET).expect("parses");
    doc.update(viewport(400.0, 400.0))
        .expect("updates")
        .shape_changes_taken();
    (Rc::new(RefCell::new(doc)), wrap, input)
}

/// Whether the next update frees a shape slot.
fn frees_a_shape(doc: &Rc<RefCell<Document>>) -> bool {
    let mut doc = doc.borrow_mut();
    let painted = doc.update(viewport(400.0, 400.0)).expect("updates");
    let (_, changes) = painted.shape_changes();
    changes.iter().any(|(_, entry)| entry.is_none())
}

#[test]
fn a_shape_tick_unchecked_is_freed() {
    // Given
    let (doc, _, _) = drawn();

    // When: a click unchecks it
    Document::pointer_pressed(&doc, [150.0, 150.0]);
    Document::pointer_released(&doc, [150.0, 150.0]);

    // Then
    assert!(frees_a_shape(&doc));
}

#[test]
fn a_shape_tick_shrunk_to_the_icon_route_is_freed() {
    // Given
    let (doc, _, input) = drawn();

    // When
    doc.borrow_mut().set_attribute(input, "class", "small");

    // Then
    assert!(frees_a_shape(&doc));
}

#[test]
fn a_shape_tick_given_display_none_is_freed() {
    // Given
    let (doc, _, input) = drawn();

    // When
    doc.borrow_mut().set_attribute(input, "class", "gone");

    // Then
    assert!(frees_a_shape(&doc));
}

#[test]
fn a_shape_tick_under_an_ancestor_given_display_none_is_freed() {
    // Given
    let (doc, wrap, _) = drawn();

    // When
    doc.borrow_mut().set_attribute(wrap, "class", "gone");

    // Then
    assert!(frees_a_shape(&doc));
}

#[test]
fn a_shape_tick_whose_box_is_no_longer_a_checkbox_is_freed() {
    // Given
    let (doc, _, input) = drawn();

    // When
    doc.borrow_mut().set_attribute(input, "type", "text");

    // Then
    assert!(frees_a_shape(&doc));
}
