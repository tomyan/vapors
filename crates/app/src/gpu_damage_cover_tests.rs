//! Damage regions an opaque card covers (`painter_cover.rs`, entry 321
//! G4): the quads and shadows under the card, and the region's clear, are
//! drawn only outside it, and the frame still equals a full draw. Each
//! case also says whether the rule held back any draw, so a pass is not
//! a frame the rule never touched. The mark that changes is translucent,
//! so it is no occluder of its own region.

use std::{cell::RefCell, rc::Rc};

use vapors_dom::{Dom, NodeId};
use vapors_elements::Document;
use vapors_gpu_harness::gpu;
use vapors_text::FontSystem;

use crate::ElementsApp;
use crate::gpu_hover_tests::{draw, full_draw};

const SIZE: u32 = 320;
const CSS: &str = "body { margin: 0; } \
    .page { position: absolute; left: 0; top: 0; width: 320px; height: 320px; \
        background-color: #e0e7ff; } \
    .scroller { position: absolute; left: 0; top: 0; width: 320px; height: 320px; overflow: auto; } \
    .tall { height: 900px; } \
    .card { position: absolute; left: 30px; top: 40px; width: 240px; height: 200px; \
        border-radius: 12px; background-color: #ffffff; box-shadow: 0 4px 12px #11182766; } \
    .card.glass { background-color: #ffffffe6; } \
    .row { height: 30px; border-bottom: 1px solid #e5e7eb; } \
    .mark { position: absolute; width: 60px; height: 12px; background-color: #93c5fd80; } \
    .mark.warm { background-color: #fca5a580; } \
    .inside { left: 100px; top: 90px; } \
    .corner { left: 0px; top: 0px; width: 24px; height: 24px; } \
    .peek { left: 180px; top: 120px; width: 90px; }";

struct Page {
    doc: Rc<RefCell<Document>>,
    scroller: NodeId,
    mark: NodeId,
}

/// An opaque page fill, a scroller over it holding a card with a shadow,
/// rows and a mark placed by `mark_class`; the card's own class is
/// `card_class`.
fn page(card_class: &str, mark_class: &str) -> Page {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_stylesheet("cover.css", CSS).unwrap();
    let body = doc.body();
    child(&mut doc, body, "page");
    let scroller = child(&mut doc, body, "scroller");
    let tall = child(&mut doc, scroller, "tall");
    let card = child(&mut doc, tall, card_class);
    for _ in 0..5 {
        child(&mut doc, card, "row");
    }
    let mark = child(&mut doc, card, mark_class);
    Page {
        doc: Rc::new(RefCell::new(doc)),
        scroller,
        mark,
    }
}

fn child(doc: &mut Document, parent: NodeId, class: &str) -> NodeId {
    let node = doc.create_element("div");
    doc.set_attribute(node, "class", class);
    doc.append(parent, node);
    node
}

/// Draws the page scrolled by `scrolled`, warms its mark (and its
/// twin's), draws again, and returns the draws the cover held back and
/// whether the pixels equal a full draw of the twin.
fn warmed(card_class: &str, mark_class: &'static str, scrolled: f32) -> (u64, bool) {
    let gpu = gpu();
    let (page, twin) = (page(card_class, mark_class), page(card_class, mark_class));
    for p in [&page, &twin] {
        p.doc.borrow_mut().scroll_to(p.scroller, [0.0, scrolled]);
    }
    let mut app = ElementsApp::new(page.doc.clone());
    draw(&mut app, &gpu, SIZE);
    for p in [&page, &twin] {
        let class = format!("{mark_class} warm");
        p.doc.borrow_mut().set_attribute(p.mark, "class", &class);
    }
    let pixels = draw(&mut app, &gpu, SIZE);
    let held_back = app.frame_counts().draws_under_cover;
    (held_back, pixels == full_draw(&twin.doc, &gpu, SIZE))
}

#[test]
fn gpu_a_region_inside_an_opaque_card_draws_nothing_under_it_and_equals_a_full_draw() {
    // When: a mark inside the card changes
    let (held_back, equal) = warmed("card", "mark inside", 0.0);

    // Then: the page fill and the card's shadow are not drawn there
    assert!(
        held_back >= 2,
        "the cover held back {held_back} draws, not the fill's and the shadow's"
    );
    assert!(equal, "the covered region differs from a full draw");
}

#[test]
fn gpu_a_region_over_the_cards_edge_draws_the_shadow_outside_it_and_equals_a_full_draw() {
    // When: a mark reaching out past the card's right edge changes
    let (held_back, equal) = warmed("card", "mark peek", 0.0);

    // Then
    assert!(held_back >= 2, "the cover held back {held_back} draws");
    assert!(
        equal,
        "the region over the card's edge differs from a full draw"
    );
}

#[test]
fn gpu_a_region_at_the_cards_rounded_corner_equals_a_full_draw() {
    // When: a mark in the card's rounded top-left corner changes
    let (_, equal) = warmed("card", "mark corner", 0.0);

    // Then
    assert!(
        equal,
        "the region at the rounded corner differs from a full draw"
    );
}

#[test]
fn gpu_a_translucent_card_hides_nothing_under_it_and_equals_a_full_draw() {
    // When: the card's background is 90% opaque
    let (held_back, equal) = warmed("card glass", "mark inside", 0.0);
    let (opaque_held_back, _) = warmed("card", "mark inside", 0.0);

    // Then: the occluder is the page fill under it, so its shadow and the
    // fill are drawn
    assert!(
        held_back + 2 <= opaque_held_back,
        "the translucent card held back {held_back} draws, the opaque one {opaque_held_back}"
    );
    assert!(
        equal,
        "the region under the translucent card differs from a full draw"
    );
}

#[test]
fn gpu_a_region_in_a_scrolled_card_equals_a_full_draw() {
    // When: the scroller is scrolled by 25 px and a mark in the card changes
    let (held_back, equal) = warmed("card", "mark inside", 25.0);

    // Then
    assert!(held_back >= 2, "the cover held back {held_back} draws");
    assert!(
        equal,
        "the region in the scrolled card differs from a full draw"
    );
}
