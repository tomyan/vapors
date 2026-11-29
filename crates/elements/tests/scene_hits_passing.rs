//! A `gpu-surface` whose `pointer-events` is `none`, lying over other
//! content, with a watched scene (docs/gpu-surface.md, "Input"): a mesh
//! whose anchor takes the pointer is the target where the scene answers
//! it, and everywhere else the pointer goes to what is painted below
//! the surface. A 3D object in front of an HTML panel is hit where it
//! is drawn, the panel where it is not (docs/plans/one-tree.md, slice
//! T1).
//!
//! The page is `scene_hits_page`'s with the surface positioned, so it
//! paints over `div.side`, and `side` pulled up under it: `side` spans
//! y 54 to 74 across the page, the surface's content box x 22 to 222
//! and y 12 to 112.

use crate::support;

use std::cell::RefCell;
use std::rc::Rc;
use support::pointer::record;
use support::scene_hits_page::{Answer, Page, page};
use vapors_dom::Dom;
use vapors_elements::Document;

const PASSING: &str = "gpu-surface { position: relative; pointer-events: none; } \
    .side { margin-top: -60px; }";

/// Over `a`'s half of the surface and over `side`.
const A_OVER_SIDE: [f32; 2] = [72.0, 60.0];
/// Over `b`'s half of the surface and over `side`.
const B_OVER_SIDE: [f32; 2] = [172.0, 60.0];
/// Over `a`'s half of the surface, above `side`: the body is below.
const A_OVER_BODY: [f32; 2] = [72.0, 30.0];
/// On the surface's left border (x 20 to 22) and over `side`.
const BORDER_OVER_SIDE: [f32; 2] = [21.0, 60.0];

fn passing(css: &str) -> Page {
    page(&format!("{PASSING}\n{css}"))
}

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
            .any(|refusal| refusal.contains("the camera is gone")),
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
