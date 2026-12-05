//! The page the out-of-flow reuse tests share (docs/plans/
//! resize-keeps-styles.md, slice 2): html > body > `rows` rows, each
//! the containing block of one absolutely positioned cell holding two
//! parts of 30 by 10 px, and text when asked. No style reads the
//! viewport, so a width change restyles nothing and the rows alone
//! change width. A test holds a resized document against the same
//! document updated from scratch (`oracle.rs`).

use std::cell::RefCell;
use std::rc::Rc;

use vapors_dom::{Dom, NodeId};
use vapors_elements::{Document, Viewport};

use super::basics::{document, element, text, viewport};
use super::oracle::assert_matches_full;

/// A cell 60 px wide by its parts, 8 px from its row's left edge.
pub const BASE: &str = "body { margin: 0; } \
    .row { position: relative; height: 20px; } \
    .cell { position: absolute; left: 8px; top: 0; height: 19px; display: flex; } \
    .part { flex: none; width: 30px; height: 10px; } \
    .wide { width: 50px; }";

pub struct OofPage {
    pub doc: Rc<RefCell<Document>>,
    pub rows: Vec<NodeId>,
    pub cells: Vec<NodeId>,
    /// Each cell's two parts, in order.
    pub parts: Vec<NodeId>,
}

/// What a page is made of: its row count, the CSS after [`BASE`], and
/// the text each cell ends with, if any.
#[derive(Clone, Copy)]
pub struct Made<'a> {
    pub rows: usize,
    pub css: &'a str,
    pub text: Option<&'a str>,
}

/// The page, updated once at `width` by 300.
pub fn made(made: Made<'_>, width: f32) -> OofPage {
    let mut doc = document();
    let body = doc.body();
    let (mut rows, mut cells, mut parts) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..made.rows {
        let row = element(&mut doc, body, "div", "row");
        let cell = element(&mut doc, row, "div", "cell");
        parts.push(element(&mut doc, cell, "div", "part"));
        parts.push(element(&mut doc, cell, "div", "part"));
        if let Some(words) = made.text {
            text(&mut doc, cell, words);
        }
        rows.push(row);
        cells.push(cell);
    }
    doc.add_stylesheet("app.css", &format!("{BASE} {}", made.css))
        .expect("parses");
    doc.update(viewport(width, 300.0)).expect("updates");
    OofPage {
        doc: Rc::new(RefCell::new(doc)),
        rows,
        cells,
        parts,
    }
}

impl OofPage {
    /// Updates at `width` by 300; the boxes the update laid out.
    pub fn laid_out_at(&self, width: f32) -> usize {
        let mut doc = self.doc.borrow_mut();
        doc.update(viewport(width, 300.0)).expect("updates");
        doc.update_counts().boxes_laid_out
    }

    /// The border box of `node` as `[x, y, width, height]`.
    pub fn rect(&self, node: NodeId) -> [f32; 4] {
        let doc = self.doc.borrow();
        let painted = doc.painted().expect("updated");
        let found = painted.border_box(node).expect("laid out");
        [found.x, found.y, found.width, found.height]
    }

    /// Sets `node`'s class; the next update restyles it.
    pub fn set_class(&self, node: NodeId, class: &str) {
        self.doc.borrow_mut().set_attribute(node, "class", class);
    }

    /// Updates at `width` and panics unless the result is what the same
    /// document gives updated from scratch there, where no box has been
    /// asked before. The document is left updated from scratch.
    pub fn assert_fresh_at(&self, width: f32, step: &str) {
        let size: Viewport = viewport(width, 300.0);
        assert_matches_full(&self.doc, size, step);
    }
}

/// The boxes the last width change of `widths` lays out for each row
/// more, on a page first shown at the first of them and taken through
/// the rest: the count on a page of 12 rows less that on one of 4,
/// over the 8 rows between, so the boxes outside the rows cancel. Both
/// pages are also held against a fresh update at the last width.
pub fn laid_out_per_row(css: &str, text: Option<&str>, widths: &[f32]) -> usize {
    let [first, between @ .., last] = widths else {
        panic!("{widths:?}: a first width and a last");
    };
    let count = |rows: usize| {
        let page = made(Made { rows, css, text }, *first);
        for width in between {
            page.laid_out_at(*width);
        }
        let laid_out = page.laid_out_at(*last);
        page.assert_fresh_at(*last, &format!("{rows} rows, {widths:?}, `{css}`"));
        laid_out
    };
    let (few, many) = (count(4), count(12));
    let more = many.checked_sub(few).expect("more rows lay out no fewer");
    assert_eq!(more % 8, 0, "{more} boxes more for 8 rows more, `{css}`");
    more / 8
}
