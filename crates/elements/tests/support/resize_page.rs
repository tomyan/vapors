//! The page the viewport-resize tests share (docs/plans/
//! resize-keeps-styles.md): html > body > list > 10 rows, each with an
//! absolutely positioned cell of text, and a note whose text wraps in a
//! narrow window. 24 elements. A test holds a resized document against
//! the same document updated from scratch at that viewport
//! (`oracle.rs`: styles, boxes, the display list, clips and hits).

use std::cell::RefCell;
use std::rc::Rc;

use vapors_dom::{Dom, NodeId};
use vapors_elements::{Document, UpdateCounts, Viewport};

use super::basics::{document, element, text};
use super::oracle::assert_matches_full;

/// Every element of the page.
pub const ALL: usize = 24;

/// Styles that read nothing from the viewport.
pub const PLAIN: &str = "body { margin: 0; } \
    .row { position: relative; box-sizing: border-box; height: 20px; border-bottom: 1px solid black; } \
    .cell { position: absolute; left: 8px; top: 0; height: 19px; } \
    .tall { height: 30px; } \
    .note { padding: 4px; }";

const NOTE: &str = "a note long enough to take several lines in a window two hundred pixels wide";

pub struct Page {
    pub doc: Rc<RefCell<Document>>,
    pub body: NodeId,
    pub rows: Vec<NodeId>,
    pub cells: Vec<NodeId>,
    pub note: NodeId,
}

/// A 1x viewport.
pub fn at(width: f32, height: f32) -> Viewport {
    scaled(width, height, 1.0)
}

pub fn scaled(width: f32, height: f32, scale: f32) -> Viewport {
    Viewport {
        width,
        height,
        scale,
    }
}

/// The page under [`PLAIN`] and `css`, updated once at `viewport`.
pub fn page(css: &str, viewport: Viewport) -> Page {
    let mut doc = document();
    let body = doc.body();
    let list = element(&mut doc, body, "div", "list");
    let (mut rows, mut cells) = (Vec::new(), Vec::new());
    for r in 0..10 {
        let row = element(&mut doc, list, "div", "row");
        let cell = element(&mut doc, row, "div", "cell");
        text(&mut doc, cell, &format!("row {r}"));
        rows.push(row);
        cells.push(cell);
    }
    let note = element(&mut doc, body, "div", "note");
    text(&mut doc, note, NOTE);
    doc.add_stylesheet("app.css", &format!("{PLAIN} {css}"))
        .expect("parses");
    doc.update(viewport).expect("updates");
    Page {
        doc: Rc::new(RefCell::new(doc)),
        body,
        rows,
        cells,
        note,
    }
}

impl Page {
    /// Updates at `viewport`; the update's counts.
    pub fn update(&self, viewport: Viewport) -> UpdateCounts {
        let mut doc = self.doc.borrow_mut();
        doc.update(viewport).expect("updates");
        doc.update_counts()
    }

    /// Sets `node`'s `name` attribute; the next update restyles it.
    pub fn set(&self, node: NodeId, name: &str, value: &str) {
        self.doc.borrow_mut().set_attribute(node, name, value);
    }

    /// The border box of `node` as `[x, y, width, height]`.
    pub fn rect(&self, node: NodeId) -> [f32; 4] {
        let doc = self.doc.borrow();
        let painted = doc.painted().expect("updated");
        let found = painted.border_box(node).expect("laid out");
        [found.x, found.y, found.width, found.height]
    }

    /// The computed `color` of `node`, as CSS.
    pub fn color(&self, node: NodeId) -> String {
        let doc = self.doc.borrow();
        let style = doc.computed_style(node).expect("styled");
        style.get_by_name("color").expect("a property").to_css()
    }

    /// Updates at `viewport` and panics unless the result is what the
    /// same document gives updated from scratch there. The document is
    /// left updated from scratch: nothing kept, no evidence of earlier
    /// reads.
    pub fn assert_fresh_at(&self, viewport: Viewport, step: &str) {
        assert_matches_full(&self.doc, viewport, step);
    }
}
