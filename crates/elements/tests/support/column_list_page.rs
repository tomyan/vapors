//! The page the lane size-query tests share (entry 238): the
//! dashboard's shape, a flex column whose one item is a block list of
//! auto height, holding `rows` rows of 20 px. Both containers are laid
//! out by lanes. The column asks the list its height before laying it
//! out, and a width change gives the list's lane another share, so
//! each of those asks reaches every row. A test holds a resized
//! document against the same document updated from scratch
//! (`oracle.rs`).

use std::cell::RefCell;
use std::rc::Rc;

use vapors_dom::{Dom, NodeId};
use vapors_elements::{Document, UpdateCounts};

use super::basics::{document, element, viewport};
use super::oracle::assert_matches_full;

pub const BASE: &str = "html, body { height: 100%; } \
    body { margin: 0; display: flex; flex-direction: column; } \
    .list { flex: none; } \
    .row { height: 20px; } \
    .tall { height: 30px; } \
    .half { height: 50%; }";

pub struct ColumnList {
    pub doc: Rc<RefCell<Document>>,
    pub list: NodeId,
    pub rows: Vec<NodeId>,
}

/// The page of `rows` rows under [`BASE`] and `css`, updated once at
/// `width` by 300.
pub fn column_list(rows: usize, css: &str, width: f32) -> ColumnList {
    let mut doc = document();
    let body = doc.body();
    let list = element(&mut doc, body, "div", "list");
    let rows = (0..rows)
        .map(|_| element(&mut doc, list, "div", "row"))
        .collect();
    doc.add_stylesheet("app.css", &format!("{BASE} {css}"))
        .expect("parses");
    doc.update(viewport(width, 300.0)).expect("updates");
    ColumnList {
        doc: Rc::new(RefCell::new(doc)),
        list,
        rows,
    }
}

impl ColumnList {
    /// Updates at `width` by 300; the update's counts.
    pub fn update_at(&self, width: f32) -> UpdateCounts {
        let mut doc = self.doc.borrow_mut();
        doc.update(viewport(width, 300.0)).expect("updates");
        doc.update_counts()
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
    /// document gives updated from scratch there. The document is left
    /// updated from scratch.
    pub fn assert_fresh_at(&self, width: f32, step: &str) {
        assert_matches_full(&self.doc, viewport(width, 300.0), step);
    }
}

/// What a width change counts for each row more.
pub struct PerRow {
    /// Times a lane asked the row (`lane_children_asked`).
    pub asked: usize,
    /// Times the row was laid out (`boxes_laid_out`).
    pub laid_out: usize,
}

/// What a width change from `from` to `to` counts for each row more:
/// the counts of the update on a page of 12 rows less those on one of
/// 4, over the 8 rows between, so what is outside the rows cancels.
/// Both pages are also held against a fresh update at `to`.
pub fn per_row(css: &str, (from, to): (f32, f32)) -> PerRow {
    let counted = |rows: usize| {
        let page = column_list(rows, css, from);
        let counts = page.update_at(to);
        page.assert_fresh_at(to, &format!("{rows} rows, {from} to {to}, `{css}`"));
        counts
    };
    let (few, many) = (counted(4), counted(12));
    let each = |more: usize| {
        assert_eq!(more % 8, 0, "{more} more for 8 rows more, `{css}`");
        more / 8
    };
    PerRow {
        asked: each(many.lane_children_asked - few.lane_children_asked),
        laid_out: each(many.boxes_laid_out - few.boxes_laid_out),
    }
}
