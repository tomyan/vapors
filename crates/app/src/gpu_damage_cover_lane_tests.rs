//! A lane's rows are no occluders (`painter_cover.rs`, entry 321 G4): a
//! lane batch's items are in their row's own coordinates, placed by the
//! row's offset, which the cover's geometry does not apply. The first
//! row sits at the card's top, 10 px down the page, so in its own
//! coordinates it covers the page's top 10 px, where the card's shadow
//! shows. A translucent mark there changes; taken as an occluder, the
//! row would keep the region's clear and the shadow from being drawn.

use std::{cell::RefCell, rc::Rc};

use vapors_dom::{Dom, NodeId};
use vapors_elements::Document;
use vapors_gpu_harness::gpu;
use vapors_text::FontSystem;

use crate::ElementsApp;
use crate::gpu_hover_tests::{draw, full_draw};

const SIZE: u32 = 320;
/// 40 rows, more than a lane's 32; the mark reaches 30 px up out of the
/// first row, past the card's top.
const CSS: &str = "body { margin: 0; } \
    .card { position: absolute; left: 30px; top: 10px; width: 240px; \
        background-color: #ffffff; box-shadow: 0 0 12px 6px #111827; } \
    .row { position: relative; height: 40px; margin-bottom: 40px; background-color: #6366f1; } \
    .mark { position: absolute; left: 40px; top: -30px; width: 60px; height: 30px; \
        background-color: #93c5fd80; } \
    .mark.warm { background-color: #fca5a580; }";

struct Page {
    doc: Rc<RefCell<Document>>,
    mark: NodeId,
}

fn page() -> Page {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_stylesheet("lane.css", CSS).unwrap();
    let body = doc.body();
    let card = child(&mut doc, body, "card");
    let rows: Vec<NodeId> = (0..40).map(|_| child(&mut doc, card, "row")).collect();
    let mark = child(&mut doc, rows[0], "mark");
    Page {
        doc: Rc::new(RefCell::new(doc)),
        mark,
    }
}

fn child(doc: &mut Document, parent: NodeId, class: &str) -> NodeId {
    let node = doc.create_element("div");
    doc.set_attribute(node, "class", class);
    doc.append(parent, node);
    node
}

#[test]
fn gpu_a_lane_row_is_no_occluder_and_a_region_above_it_equals_a_full_draw() {
    // Given
    let gpu = gpu();
    let (page, twin) = (page(), page());
    let mut app = ElementsApp::new(page.doc.clone());
    draw(&mut app, &gpu, SIZE);

    // When: the mark above the first row changes
    for p in [&page, &twin] {
        p.doc
            .borrow_mut()
            .set_attribute(p.mark, "class", "mark warm");
    }
    let pixels = draw(&mut app, &gpu, SIZE);

    // Then
    assert!(
        pixels == full_draw(&twin.doc, &gpu, SIZE),
        "the region over the first lane row's own coordinates differs from a full draw"
    );
}
