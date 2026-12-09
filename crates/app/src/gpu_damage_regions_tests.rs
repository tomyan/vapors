//! Frames that draw several damage regions at once equal full draws:
//! regions apart, one over content clipped by a scroll container
//! (`overflow: auto`) and one outside it, and two regions over the same
//! run, which draws under each region's scissor.

use std::{cell::RefCell, rc::Rc};

use vapors_dom::{Dom, NodeId};
use vapors_elements::Document;
use vapors_gpu_harness::gpu;
use vapors_text::FontSystem;

use crate::gpu_hover_tests::{draw, full_draw};
use crate::{Drew, ElementsApp};

const SIZE: u32 = 320;
const CSS: &str = "body { margin: 0; } \
    .list { overflow: auto; height: 120px; width: 160px; margin: 8px; } \
    .row { height: 16px; margin: 4px; background-color: #93c5fd; } \
    .far { position: absolute; left: 240px; top: 260px; width: 40px; height: 30px; \
        background-color: #a7f3d0; } \
    .warm { background-color: #fca5a5; }";

struct Page {
    doc: Rc<RefCell<Document>>,
    rows: Vec<NodeId>,
    far: NodeId,
}

/// Ten rows in a list that scrolls (they overflow its 120 px), and a box
/// far from it.
fn page() -> Page {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_stylesheet("regions.css", CSS).unwrap();
    let body = doc.body();
    let list = child(&mut doc, body, "list");
    let rows = (0..10).map(|_| child(&mut doc, list, "row")).collect();
    let far = child(&mut doc, body, "far");
    Page {
        doc: Rc::new(RefCell::new(doc)),
        rows,
        far,
    }
}

fn child(doc: &mut Document, parent: NodeId, class: &str) -> NodeId {
    let node = doc.create_element("div");
    doc.set_attribute(node, "class", class);
    doc.append(parent, node);
    node
}

/// Gives the nodes `pick` chooses on a page and its twin their classes
/// in one update, draws the page's frame, and returns how it drew and
/// whether its pixels equal a full draw of the twin.
fn warmed_together(pick: impl Fn(&Page) -> Vec<(NodeId, &'static str)>) -> (Drew, bool) {
    let gpu = gpu();
    let (page, twin) = (page(), page());
    let mut app = ElementsApp::new(page.doc.clone());
    draw(&mut app, &gpu, SIZE);
    for p in [&page, &twin] {
        for (node, class) in pick(p) {
            p.doc.borrow_mut().set_attribute(node, "class", class);
        }
    }
    let pixels = draw(&mut app, &gpu, SIZE);
    let drew = app.frame_counts().drew;
    (drew, pixels == full_draw(&twin.doc, &gpu, SIZE))
}

#[test]
fn gpu_regions_in_and_outside_a_scroll_container_equal_a_full_draw() {
    // When: a row in the scrolling list and the far box change together
    let (drew, equal) = warmed_together(|p| vec![(p.rows[1], "row warm"), (p.far, "far warm")]);

    // Then: two regions drawn in one frame, the clipped row among them
    assert_eq!(drew, Drew::Regions(2));
    assert!(equal, "the two-region draw differs from a full draw");
}

#[test]
fn gpu_two_regions_over_one_run_equal_a_full_draw() {
    // When: two rows apart in the list change, so the rows' one run
    // draws under both regions' scissors
    let (drew, equal) = warmed_together(|p| vec![(p.rows[1], "row warm"), (p.rows[4], "row warm")]);

    // Then
    assert_eq!(drew, Drew::Regions(2));
    assert!(equal, "the two-region draw differs from a full draw");
}
