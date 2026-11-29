//! A `gpu-surface` whose `pointer-events` is `none`, lying over other
//! content, with a watched scene (docs/gpu-surface.md, "Input"): a mesh
//! whose anchor takes the pointer is the target where the scene answers
//! it, and everywhere else the pointer goes to what is painted below
//! the surface. A 3D object in front of an HTML panel is hit where it
//! is drawn, the panel where it is not (docs/plans/one-tree.md, slice
//! T1). The page is `scene_hits_page::passing`'s; the events and the
//! hover are in `scene_hits_passing_events.rs`.

use crate::support;

use support::scene_hits_page::{
    A_OVER_BODY, A_OVER_SIDE, Answer, B_OVER_SIDE, BORDER_OVER_SIDE, page, passing,
};
use vapors_dom::Dom;

#[test]
fn the_surface_is_painted_over_side_so_one_that_takes_the_pointer_hides_it() {
    // Given: the page as the other tests have it, the surface taking
    // the pointer: this is what `pointer-events: none` changes
    let page = page("gpu-surface { position: relative; } .side { margin-top: -60px; }");
    page.answer.set(Answer::Nothing);

    // Then
    assert_eq!(page.hit(A_OVER_SIDE), Some(page.surface));
    assert_eq!(page.hit(BORDER_OVER_SIDE), Some(page.surface));
}

#[test]
fn a_mesh_on_a_surface_that_passes_the_pointer_is_the_target() {
    // Given
    let page = passing("");

    // Then
    assert_eq!(page.hit(A_OVER_SIDE), Some(page.a));
    assert_eq!(page.hit(B_OVER_SIDE), Some(page.b));
    assert_eq!(page.hit(A_OVER_BODY), Some(page.a));
}

#[test]
fn the_scene_is_asked_once_with_the_point_from_the_content_box() {
    // Given
    let page = passing("");

    // When
    page.hit(A_OVER_SIDE);

    // Then
    assert_eq!(*page.asks.borrow(), [([50.0, 48.0], [200.0, 100.0])]);
}

#[test]
fn where_the_scene_answers_nothing_what_is_painted_below_is_the_target() {
    // Given
    let page = passing("");
    page.answer.set(Answer::Nothing);
    let body = page.doc.borrow().body();

    // Then
    assert_eq!(page.hit(A_OVER_SIDE), Some(page.side));
    assert_eq!(page.hit(A_OVER_BODY), Some(body));
}

#[test]
fn a_mesh_that_does_not_take_the_pointer_passes_it_below() {
    for css in [".a { pointer-events: none; }", ".a { visibility: hidden; }"] {
        // Given
        let page = passing(css);

        // Then: the source passes over a; b still takes it
        assert_eq!(page.hit(A_OVER_SIDE), Some(page.side), "{css}");
        assert_eq!(page.hit(B_OVER_SIDE), Some(page.b), "{css}");
    }
}

#[test]
fn the_border_of_a_surface_that_passes_the_pointer_passes_it_and_does_not_ask() {
    // Given
    let page = passing("");

    // Then
    assert_eq!(page.hit(BORDER_OVER_SIDE), Some(page.side));
    assert!(page.asks.borrow().is_empty());
}

#[test]
fn a_hidden_surface_asks_nothing() {
    // Given: nothing of the scene is drawn
    let page = passing("gpu-surface { visibility: hidden; }");

    // Then
    assert_eq!(page.hit(A_OVER_SIDE), Some(page.side));
    assert!(page.asks.borrow().is_empty());
}

#[test]
fn with_no_scene_watched_on_the_surface_the_pointer_passes() {
    // Given: the scene is watched on "view", and the surface is "other"
    let page = passing("");
    page.doc
        .borrow_mut()
        .set_attribute(page.surface, "name", "other");
    page.update();

    // Then
    assert_eq!(page.hit(A_OVER_SIDE), Some(page.side));
    assert!(page.asks.borrow().is_empty());
}

#[test]
fn a_failing_source_passes_the_pointer_below_and_refuses_the_next_update() {
    // Given
    let page = passing("");
    page.answer.set(Answer::Fails);

    // When
    let hit = page.hit(A_OVER_SIDE);

    // Then
    assert_eq!(hit, Some(page.side));
    let refusals = page.refusals();
    assert!(
        refusals
            .iter()
            .any(|refusal| refusal.contains("the camera is gone")
                && refusal.contains("answered as where the scene answers no node")),
        "{refusals:?}"
    );
}

#[test]
fn the_box_under_the_pointer_is_the_one_below_the_surface() {
    // Given: `Painted::hit` answers boxes only; scrolling starts there
    let page = passing("");

    // Then: not the surface, though its scene answers a mesh there
    let doc = page.doc.borrow();
    let painted = doc.painted().expect("painted");
    assert_eq!(painted.hit(A_OVER_SIDE), Some(page.side));
}

#[test]
fn a_removed_surface_that_passed_the_pointer_still_passes_it() {
    // Given: removed since the last update, so its hit is still kept
    let page = passing("");

    // When
    page.doc.borrow_mut().remove(page.surface);

    // Then: as before it was removed where its scene answers nothing
    assert_eq!(page.hit(A_OVER_SIDE), Some(page.side));
    assert!(page.asks.borrow().is_empty());
}

#[test]
fn a_surface_with_no_scene_over_one_with_a_mesh_passes_the_pointer_to_the_mesh() {
    // Given: a second surface, painted over the first, no scene on it
    let page = passing(".top { position: absolute; left: 0; top: 0; margin: 0; }");
    {
        let mut doc = page.doc.borrow_mut();
        let body = doc.body();
        let top = doc.create_element("gpu-surface");
        doc.set_attribute(top, "name", "top");
        doc.set_attribute(top, "class", "top");
        doc.append(body, top);
    }
    page.update();

    // Then: both pass it; the lower one's scene answers
    assert_eq!(page.hit(A_OVER_SIDE), Some(page.a));
    page.answer.set(Answer::Nothing);
    assert_eq!(page.hit(A_OVER_SIDE), Some(page.side));
}
