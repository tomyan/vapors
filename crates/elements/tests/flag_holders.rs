//! `:hover`, `:active` and the focus flags leave every element that
//! held them when they move, where a holder was removed or put under
//! another parent since (docs/plans/flag-holders.md).

use crate::support;

use std::cell::RefCell;
use std::rc::Rc;

use support::pointer::quad_colours;
use support::{document, element, viewport};
use vapors_dom::{Dom, NodeId};
use vapors_elements::{Document, Focus};

const SHEET: &str = "body { margin: 0; } .a, .b { height: 20px; } .p1 { min-height: 10px; } \
    .p1:hover { background-color: #ff0000; } .p2:hover { background-color: #0000ff; } \
    .p1:active { background-color: #00ff00; }";
const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

struct Page {
    doc: Rc<RefCell<Document>>,
    p2: NodeId,
    a: NodeId,
}

/// body > .p1 > .a (y 0..20), body > .p2 > .b (y 20..40); updated once.
/// .p1 is 10 px high without .a, so it still paints where it keeps a
/// flag.
fn page() -> Page {
    let mut doc = document();
    let body = doc.body();
    let p1 = element(&mut doc, body, "div", "p1");
    let a = element(&mut doc, p1, "div", "a");
    let p2 = element(&mut doc, body, "div", "p2");
    element(&mut doc, p2, "div", "b");
    doc.add_stylesheet("app.css", SHEET).expect("parses");
    let doc = Rc::new(RefCell::new(doc));
    update(&doc);
    Page { doc, p2, a }
}

fn update(doc: &Rc<RefCell<Document>>) {
    doc.borrow_mut()
        .update(viewport(100.0, 100.0))
        .expect("updates");
}

#[test]
fn hover_shows_on_the_parent_of_the_hovered_element() {
    // Given
    let page = page();

    // When
    Document::pointer_moved(&page.doc, [5.0, 5.0]);
    update(&page.doc);

    // Then
    assert_eq!(quad_colours(&page.doc), [RED]);
}

#[test]
fn a_removed_hovered_element_leaves_its_parent_unhovered_when_the_pointer_leaves() {
    // Given: .a is hovered, so .p1 is too
    let page = page();
    Document::pointer_moved(&page.doc, [5.0, 5.0]);

    // When: .a is removed, and the pointer leaves before any update
    page.doc.borrow_mut().remove(page.a);
    Document::pointer_left(&page.doc);
    update(&page.doc);

    // Then
    assert_eq!(quad_colours(&page.doc), [[0_u8; 4]; 0]);
}

#[test]
fn a_hovered_element_moved_to_another_parent_leaves_both_unhovered_when_the_pointer_leaves() {
    // Given: .a is hovered, so .p1 is too
    let page = page();
    Document::pointer_moved(&page.doc, [5.0, 5.0]);

    // When: .a moves under .p2, and the pointer leaves before any update
    page.doc.borrow_mut().append(page.p2, page.a);
    Document::pointer_left(&page.doc);
    update(&page.doc);

    // Then: neither the parent it had nor the one it has shows :hover
    assert_eq!(quad_colours(&page.doc), [[0_u8; 4]; 0]);
}

#[test]
fn a_hover_that_moves_after_its_element_changed_parent_leaves_the_old_parent() {
    // Given: .a is hovered, so .p1 is too
    let page = page();
    Document::pointer_moved(&page.doc, [5.0, 15.0]);
    update(&page.doc);

    // When: .a moves under .p2, below .b (now y 10..30), which comes
    // under the pointer; the second update shows the moved hover
    page.doc.borrow_mut().append(page.p2, page.a);
    update(&page.doc);
    update(&page.doc);

    // Then: .p2 shows :hover and .p1 does not
    assert_eq!(quad_colours(&page.doc), [BLUE]);
}

#[test]
fn a_removed_pressed_element_leaves_its_parent_inactive_on_release() {
    // Given: .a is pressed, so .p1 is :active
    let page = page();
    Document::pointer_pressed(&page.doc, [5.0, 5.0]);

    // When: .a is removed, the pointer comes up, then leaves
    page.doc.borrow_mut().remove(page.a);
    Document::pointer_released(&page.doc, [5.0, 5.0]);
    Document::pointer_left(&page.doc);
    update(&page.doc);

    // Then
    assert_eq!(quad_colours(&page.doc), [[0_u8; 4]; 0]);
}

#[test]
fn focus_moves_on_after_a_focused_text_field_was_removed() {
    // Given: a focused text field, which holds :focus-visible; the
    // fields are flex items with a width, as layout asks of them
    let mut doc = document();
    let body = doc.body();
    let first = element(&mut doc, body, "input", "");
    let second = element(&mut doc, body, "input", "");
    doc.add_stylesheet("app.css", "body { display: flex; } input { width: 6em; }")
        .expect("parses");
    let doc = Rc::new(RefCell::new(doc));
    update(&doc);
    assert_eq!(Document::focus(&doc, Some(first)), Focus::Done);

    // When
    doc.borrow_mut().remove(first);
    let moved = Document::focus(&doc, Some(second));
    update(&doc);

    // Then
    assert_eq!(moved, Focus::Done);
    assert_eq!(doc.borrow().active_element(), Some(second));
}
