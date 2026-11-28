//! A box is hit by its border box with its radii, as Chromium hits it
//! (the corpus's `rounded_box.events` holds Chromium's answers): a point
//! in a cut-off corner misses the box and finds what is under it, with
//! or without an overflow clip. The clips a rounded box makes for what it
//! holds are in `rounded_clip.rs`.

use crate::support;

use support::{document, element, viewport};
use vapors_dom::{Dom, NodeId};
use vapors_elements::Document;

/// A page of `css` holding one `.round` box, which holds `.over` when
/// `child`: the box, and its child if any.
fn page(css: &str, child: bool) -> (Document, NodeId, Option<NodeId>) {
    let mut doc = document();
    let body = doc.body();
    let round = element(&mut doc, body, "div", "round");
    let over = child.then(|| element(&mut doc, round, "div", "over"));
    doc.add_stylesheet("page.css", &format!("body {{ margin: 0; }} {css}"))
        .expect("parses");
    doc.update(viewport(400.0, 300.0)).expect("updates");
    (doc, round, over)
}

/// A 100 x 60 box at the page's corner with 12px corners, its top-left
/// curve centred at (12, 12).
const ROUND: &str = ".round { width: 100px; height: 60px; background-color: white; \
    border-radius: 12px; }";

#[test]
fn a_point_in_a_rounded_corner_misses_the_box_and_finds_the_body() {
    // Given
    let (doc, round, _) = page(ROUND, false);
    let painted = doc.painted().expect("painted");

    // When / Then: outside the curve (14.1px from its centre), the body;
    // on the straight top edge past the curve, and inside the curve
    // (9.9px), the box
    assert_eq!(
        painted.hit([2.0, 2.0]),
        Some(doc.body()),
        "outside the curve"
    );
    assert_eq!(
        painted.hit([13.0, 1.0]),
        Some(round),
        "on the straight edge"
    );
    assert_eq!(painted.hit([5.0, 5.0]), Some(round), "inside the curve");
}

#[test]
fn a_point_just_outside_a_top_left_curve_hits_the_box_as_in_chromium() {
    // Given: a hit is the point's 1x1 px square, which Chromium tests
    // (rounded_box.events), so it leans toward a top-left curve
    let (doc, round, _) = page(ROUND, false);
    let painted = doc.painted().expect("painted");

    // When / Then: (3, 3) is 12.7px from the curve's centre, but its
    // square reaches (4, 4), 11.3px, inside the 12px curve: the box;
    // (2, 2)'s square reaches (3, 3), 12.7px: the body
    assert_eq!(painted.hit([3.0, 3.0]), Some(round), "the square inside");
    assert_eq!(
        painted.hit([2.0, 2.0]),
        Some(doc.body()),
        "the square outside"
    );
}

#[test]
fn a_child_past_a_rounded_corner_with_no_clip_is_hit_there() {
    // Given: the box 20px in, its curve centred at (32, 32); the child
    // pushed 10px up and left past it (x 10..30, y 10..30), nothing clips
    let css = format!(
        "{ROUND} .round {{ margin: 20px; }} \
         .over {{ width: 20px; height: 20px; margin: -10px 0 0 -10px; background-color: blue; }}"
    );
    let (doc, _, over) = page(&css, true);
    let painted = doc.painted().expect("painted");

    // When / Then: outside the box's curve, on the child
    assert_eq!(painted.hit([12.0, 12.0]), over);
}

#[test]
fn a_border_radius_changed_alone_moves_the_hit() {
    // Given: the box square, so its corner is the box's
    let (mut doc, round, _) = page(ROUND, false);
    doc.set_attribute(round, "style", "border-radius: 0");
    doc.update(viewport(400.0, 300.0)).expect("updates");
    assert_eq!(doc.painted().expect("painted").hit([2.0, 2.0]), Some(round));

    // When: its radius alone comes back, the box kept and repainted
    doc.set_attribute(round, "style", "");
    doc.update(viewport(400.0, 300.0)).expect("updates");

    // Then: the corner misses it
    let painted = doc.painted().expect("painted");
    assert_eq!(painted.hit([2.0, 2.0]), Some(doc.body()), "rounded");

    // When: square again, the shape its last paint kept dropped
    doc.set_attribute(round, "style", "border-radius: 0");
    doc.update(viewport(400.0, 300.0)).expect("updates");

    // Then: the corner is the box's again
    let painted = doc.painted().expect("painted");
    assert_eq!(painted.hit([2.0, 2.0]), Some(round), "square again");
}

#[test]
fn a_rounded_box_a_sibling_moves_is_hit_by_its_curve_where_it_now_is() {
    // Given: the box under a 10px spacer, laid out once
    let css = format!("{ROUND} .spacer {{ height: 10px; }} .tall {{ height: 30px; }}");
    let mut doc = document();
    let body = doc.body();
    let spacer = element(&mut doc, body, "div", "spacer");
    let round = element(&mut doc, body, "div", "round");
    doc.add_stylesheet("page.css", &format!("body {{ margin: 0; }} {css}"))
        .expect("parses");
    doc.update(viewport(400.0, 300.0)).expect("updates");

    // When: the spacer grows 20px, moving the box down by whole pixels,
    // so its kept paint is shifted, not drawn again
    doc.set_attribute(spacer, "class", "spacer tall");
    doc.update(viewport(400.0, 300.0)).expect("updates");

    // Then: shifted; its curve now centred at (12, 42), inside it the box
    // and outside it the body (the debug build's kept-paint check holds
    // the kept shape to a fresh one too)
    assert!(
        doc.update_counts().boxes_shifted >= 1,
        "{:?}",
        doc.update_counts()
    );
    let painted = doc.painted().expect("painted");
    assert_eq!(painted.hit([5.0, 35.0]), Some(round), "inside the curve");
    assert_eq!(
        painted.hit([2.0, 32.0]),
        Some(doc.body()),
        "outside the curve"
    );
}

#[test]
fn a_scrolled_rounded_box_is_hit_by_its_curve_where_it_now_is() {
    // Given: the box under a 50px spacer in a 60px scroller, scrolled 50px,
    // so it is at the page's corner with its curve centred at (12, 12)
    let css = format!(
        "{ROUND} .scroller {{ overflow: auto; height: 60px; width: 200px; }} \
         .spacer {{ height: 50px; }}"
    );
    let mut doc = document();
    let body = doc.body();
    let scroller = element(&mut doc, body, "div", "scroller");
    element(&mut doc, scroller, "div", "spacer");
    let round = element(&mut doc, scroller, "div", "round");
    doc.add_stylesheet("page.css", &format!("body {{ margin: 0; }} {css}"))
        .expect("parses");
    doc.update(viewport(400.0, 300.0)).expect("updates");

    // When
    assert!(doc.scroll_to(scroller, [0.0, 50.0]), "scrolls");
    doc.update(viewport(400.0, 300.0)).expect("updates");
    assert_eq!(
        doc.scroll_offset(scroller),
        Some([0.0, 50.0]),
        "scrolled all 50px"
    );

    // Then: inside the curve where the box now is, the box; outside it,
    // the scroller under it
    let painted = doc.painted().expect("painted");
    assert_eq!(painted.hit([5.0, 5.0]), Some(round), "inside the curve");
    assert_eq!(painted.hit([2.0, 2.0]), Some(scroller), "outside the curve");
}

#[test]
fn a_border_radius_too_large_for_f32_makes_a_pill_that_hovers() {
    // Given: a radius past f32's range, which parses to infinity
    let css = ".round { width: 100px; height: 60px; background-color: white; \
        border-radius: 1e39px; }";
    let (doc, round, _) = page(css, false);
    let painted = doc.painted().expect("painted");

    // When / Then: hit without a panic; a pill, its ends' curves 30px
    assert_eq!(painted.hit([50.0, 30.0]), Some(round), "the middle");
    assert_eq!(
        painted.hit([2.0, 2.0]),
        Some(doc.body()),
        "outside the left end"
    );
}
