//! A paint-order change among boxes whose ink overlaps equals a full
//! draw: a positioned box with no ink of its own, its child's ink under
//! another box, raised over it by its `z-index` and lowered back.

use std::cell::RefCell;
use std::rc::Rc;

use vapors_dom::{Dom, NodeId};
use vapors_elements::Document;
use vapors_gpu_harness::gpu;
use vapors_text::FontSystem;

use crate::ElementsApp;
use crate::gpu_hover_tests::{draw, full_draw};

const SIZE: u32 = 160;
const CSS: &str = "body { margin: 0; } \
    .box { position: absolute; width: 60px; height: 60px; } \
    .a { left: 20px; top: 20px; z-index: 1; } \
    .ink { width: 60px; height: 60px; background-color: #ef4444; } \
    .b { left: 50px; top: 50px; z-index: 2; background-color: #3b82f6cc; } \
    .raised { z-index: 3; }";

/// Two boxes overlapping, `b` over `a`, `a`'s ink its child's; `a`
/// returned.
fn page() -> (Rc<RefCell<Document>>, NodeId) {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_stylesheet("order.css", CSS).expect("parses");
    let body = doc.body();
    let mut boxed = |class: &str| {
        let node = doc.create_element("div");
        doc.set_attribute(node, "class", class);
        doc.append(body, node);
        node
    };
    let a = boxed("box a");
    boxed("box b");
    let ink = doc.create_element("div");
    doc.set_attribute(ink, "class", "ink");
    doc.append(a, ink);
    (Rc::new(RefCell::new(doc)), a)
}

#[test]
fn gpu_a_box_raised_and_lowered_by_z_index_equals_full_draws() {
    let gpu = gpu();
    let ((doc, a), (twin, twin_a)) = (page(), page());
    let mut app = ElementsApp::new(doc.clone());
    draw(&mut app, &gpu, SIZE);
    for class in ["box a raised", "box a"] {
        // When
        doc.borrow_mut().set_attribute(a, "class", class);
        twin.borrow_mut().set_attribute(twin_a, "class", class);
        let pixels = draw(&mut app, &gpu, SIZE);

        // Then
        let drew = app.frame_counts().drew;
        assert!(
            pixels == full_draw(&twin, &gpu, SIZE),
            "{class}: the frame differs from a full draw (drew {drew:?})"
        );
    }
}
