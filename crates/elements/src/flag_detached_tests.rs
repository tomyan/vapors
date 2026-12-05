//! An element moved out from under the root while it holds `:hover`,
//! `:active` or `:focus`, and put back after the flag has moved on,
//! comes back without the flag, as in Chromium 157.0.8103.0
//! (`node scripts/chromium-detached-flags.mjs`, each case's "#a put
//! back" line: `a[-] p1[-]` for that flag). Main's scan did not reach
//! such an element, so it kept the flag; this differs on purpose
//! (docs/plans/flag-holders.md, which also lists where Vapors and
//! Chromium differ at the moment the element leaves).

use std::cell::RefCell;
use std::rc::Rc;

use vapors_css::tree::States;
use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::update::Viewport;

const VIEWPORT: Viewport = Viewport {
    width: 100.0,
    height: 100.0,
    scale: 1.0,
};

struct Page {
    doc: Rc<RefCell<Document>>,
    p1: NodeId,
    a: NodeId,
    b: NodeId,
    /// A `<div>` placed nowhere.
    apart: NodeId,
}

/// The fixture's page: body > #p1 > #a (y 0..20), body > #p2 > #b
/// (y 20..40), #a and #b focusable; updated once.
fn page() -> Page {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_stylesheet("app.css", "body { margin: 0; } .item { height: 20px; }")
        .expect("parses");
    let body = doc.body();
    let item_in = |doc: &mut Document| {
        let (parent, item) = (doc.create_element("div"), doc.create_element("div"));
        doc.set_attribute(item, "class", "item");
        doc.set_attribute(item, "tabindex", "0");
        doc.append(body, parent);
        doc.append(parent, item);
        (parent, item)
    };
    let ((p1, a), (_, b)) = (item_in(&mut doc), item_in(&mut doc));
    let apart = doc.create_element("div");
    doc.update(VIEWPORT).expect("updates");
    let doc = Rc::new(RefCell::new(doc));
    Page {
        doc,
        p1,
        a,
        b,
        apart,
    }
}

impl Page {
    /// #a leaves for the `<div>` placed nowhere.
    fn out(&self) {
        self.doc.borrow_mut().append(self.apart, self.a);
    }

    /// #a comes back under #p1.
    fn back(&self) {
        self.doc.borrow_mut().append(self.p1, self.a);
    }

    /// Whether #a or #p1 holds `flag`.
    fn either_holds(&self, flag: States) -> bool {
        let doc = self.doc.borrow();
        [self.a, self.p1].iter().any(|node| {
            let element = doc.arena.get(*node, "holds").element().expect("an element");
            element.states.contains(flag)
        })
    }
}

#[test]
fn hover_that_moved_while_its_element_was_out_is_not_on_it_when_it_is_back() {
    // Given: #a hovered, then out
    let page = page();
    Document::pointer_moved(&page.doc, [5.0, 5.0]);
    assert!(page.either_holds(States::HOVER));
    page.out();

    // When: the pointer moves to where nothing is, and #a comes back
    Document::pointer_moved(&page.doc, [5.0, 60.0]);
    page.back();

    // Then
    assert!(!page.either_holds(States::HOVER));
}

#[test]
fn a_press_released_while_its_element_was_out_leaves_it_inactive_when_it_is_back() {
    // Given: #a pressed, then out
    let page = page();
    Document::pointer_pressed(&page.doc, [5.0, 5.0]);
    assert!(page.either_holds(States::ACTIVE));
    page.out();

    // When: the button comes up, and #a comes back
    Document::pointer_released(&page.doc, [5.0, 5.0]);
    page.back();

    // Then
    assert!(!page.either_holds(States::ACTIVE));
}

#[test]
fn focus_that_moved_while_its_element_was_out_is_not_on_it_when_it_is_back() {
    // Given: #a focused, then out
    let page = page();
    Document::focus(&page.doc, Some(page.a));
    assert!(page.either_holds(States::FOCUS) && page.either_holds(States::FOCUS_WITHIN));
    page.out();

    // When: #b takes focus, and #a comes back
    Document::focus(&page.doc, Some(page.b));
    page.back();

    // Then: #b has focus, and #a and #p1 show none of it
    assert_eq!(page.doc.borrow().active_element(), Some(page.b));
    assert!(!page.either_holds(States::FOCUS) && !page.either_holds(States::FOCUS_WITHIN));
}
