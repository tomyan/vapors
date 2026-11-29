//! A `gpu-surface` whose `pointer-events` is `none`, lying over other
//! content, with a watched scene (docs/gpu-surface.md, "Input"): the
//! pointer passes through the whole surface to what is painted below
//! it. The scene is not asked, so a mesh whose anchor's own
//! `pointer-events` is `auto` is not hit either (Tom, 2026-11-29, lead
//! entry 157, Q31: this is kept; docs/plans/one-tree.md, section 6).
//! The page is `scene_hits_page::passing`'s: both meshes' anchors
//! compute `auto`, and the source answers a mesh at every point here.

use crate::support;

use std::cell::RefCell;
use std::rc::Rc;
use support::pointer::record;
use support::scene_hits_page::{
    A_OVER_BODY, A_OVER_SIDE, Answer, B_OVER_SIDE, BORDER_OVER_SIDE, page, passing,
};
use vapors_dom::Dom;
use vapors_elements::{Cursor, Document};

#[test]
fn the_surface_is_painted_over_side_so_one_that_takes_the_pointer_hides_it() {
    // Given: the page as the other tests have it, the surface taking
    // the pointer: this is what `pointer-events: none` changes
    let page = page("gpu-surface { position: relative; } .side { margin-top: -60px; }");

    // Then: the scene is asked and its mesh is the target
    assert_eq!(page.hit(A_OVER_SIDE), Some(page.a));
    assert_eq!(page.hit(BORDER_OVER_SIDE), Some(page.surface));
    assert_eq!(page.asks.borrow().len(), 1);
}

#[test]
fn the_pointer_passes_through_a_mesh_that_takes_it_to_what_is_painted_below() {
    // Given
    let page = passing("");
    let body = page.doc.borrow().body();

    // Then
    assert_eq!(page.hit(A_OVER_SIDE), Some(page.side));
    assert_eq!(page.hit(B_OVER_SIDE), Some(page.side));
    assert_eq!(page.hit(A_OVER_BODY), Some(body));
    assert_eq!(page.hit(BORDER_OVER_SIDE), Some(page.side));
}

#[test]
fn the_scene_is_not_asked() {
    // Given
    let page = passing("");

    // When: a hit test, a move, a press, and a node of the scene moving
    // under the resting pointer
    page.hit(A_OVER_SIDE);
    Document::pointer_moved(&page.doc, A_OVER_SIDE);
    Document::tapped(&page.doc, A_OVER_SIDE);
    page.doc.borrow_mut().hits_moved(page.scene);
    page.update();
    page.update();

    // Then
    assert!(page.asks.borrow().is_empty());
}

#[test]
fn a_failing_source_is_not_asked_so_no_update_is_refused() {
    // Given
    let page = passing("");
    page.answer.set(Answer::Fails);

    // When
    let hit = page.hit(A_OVER_SIDE);

    // Then: `update` panics on a refusal
    assert_eq!(hit, Some(page.side));
    page.update();
}

#[test]
fn a_click_reaches_the_element_below_and_neither_the_mesh_nor_the_surface() {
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

    // When
    Document::tapped(&page.doc, A_OVER_SIDE);

    // Then
    assert_eq!(*log.borrow(), ["side click"]);
}

#[test]
fn the_hover_is_the_element_belows_and_not_the_meshs() {
    // Given: each shows its hover in a colour
    let page = passing(
        ".a { color: #000000; } .a:hover { color: #ff0000; } \
         .side:hover { background-color: #ff0000; }",
    );

    // When
    Document::pointer_moved(&page.doc, A_OVER_SIDE);
    page.update();

    // Then
    assert_eq!(page.a_red(), 0.0);
    assert!(support::pointer::quad_colours(&page.doc).contains(&[255, 0, 0, 255]));
}

#[test]
fn the_cursor_is_the_element_belows_and_not_the_meshs() {
    // Given
    let page = passing(".a { cursor: pointer; } .side { cursor: crosshair; }");

    // Then
    assert_eq!(page.doc.borrow().cursor(A_OVER_SIDE), Cursor::Crosshair);
}
