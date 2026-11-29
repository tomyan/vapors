//! Events and the hover through a `gpu-surface` that passes the pointer
//! on (`scene_hits_passing.rs`): a click's path, the cursor, and the
//! hover following a mesh that moves under a resting pointer.

use crate::support;

use std::cell::RefCell;
use std::rc::Rc;
use support::pointer::record;
use support::scene_hits_page::{A_OVER_SIDE, Answer, Page, passing};
use vapors_dom::Dom;
use vapors_elements::{Cursor, Document};

#[test]
fn a_click_reaches_the_mesh_where_it_is_and_the_element_below_elsewhere() {
    // Given
    let page = passing("");
    let log = Rc::new(RefCell::new(Vec::new()));
    for (node, label) in [
        (page.a, "a"),
        (page.side, "side"),
        (page.surface, "surface"),
    ] {
        record(&page.doc, node, "click", label, &log);
    }

    // When: on the mesh, then with the mesh gone from under the point
    Document::tapped(&page.doc, A_OVER_SIDE);
    page.answer.set(Answer::Nothing);
    Document::tapped(&page.doc, A_OVER_SIDE);

    // Then: the surface is on neither path
    assert_eq!(*log.borrow(), ["a click", "side click"]);
}

#[test]
fn a_mesh_moving_under_a_resting_pointer_takes_the_hover_from_the_element_below() {
    // Given: the pointer rests on side, no mesh under it; a shows its
    // hover in its colour
    let page = passing(".a { color: #000000; } .a:hover { color: #ff0000; }");
    page.answer.set(Answer::Nothing);
    Document::pointer_moved(&page.doc, A_OVER_SIDE);
    page.update();
    assert_eq!(page.a_red(), 0.0);

    // When: the mesh moves under the pointer
    page.answer.set(Answer::Halves);
    page.doc.borrow_mut().hits_moved(page.scene);
    page.update();
    page.update();

    // Then
    assert_eq!(page.a_red(), 1.0);
}

#[test]
fn a_mesh_moving_away_gives_the_hover_to_the_element_below() {
    // Given: the pointer rests on a; side shows its hover
    let page = passing(".side:hover { background-color: #ff0000; }");
    Document::pointer_moved(&page.doc, A_OVER_SIDE);
    page.update();
    assert!(!side_is_red(&page));

    // When
    page.answer.set(Answer::Nothing);
    page.doc.borrow_mut().hits_moved(page.scene);
    page.update();
    page.update();

    // Then
    assert!(side_is_red(&page));
}

fn side_is_red(page: &Page) -> bool {
    support::pointer::quad_colours(&page.doc).contains(&[255, 0, 0, 255])
}

#[test]
fn the_cursor_is_the_meshs_where_it_is_and_the_element_belows_elsewhere() {
    // Given
    let page = passing(".a { cursor: pointer; } .side { cursor: crosshair; }");

    // Then
    assert_eq!(page.doc.borrow().cursor(A_OVER_SIDE), Cursor::Pointer);
    page.answer.set(Answer::Nothing);
    assert_eq!(page.doc.borrow().cursor(A_OVER_SIDE), Cursor::Crosshair);
}

#[test]
fn the_cursor_of_the_box_under_the_pointer_is_the_element_belows() {
    // Given: `Painted::cursor` answers boxes only, as `Painted::hit`
    let page = passing(".a { cursor: pointer; } .side { cursor: crosshair; }");

    // Then
    let doc = page.doc.borrow();
    let painted = doc.painted().expect("painted");
    assert_eq!(painted.cursor(A_OVER_SIDE), Cursor::Crosshair);
}
