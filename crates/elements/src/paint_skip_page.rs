//! The page the tests of the boxes left unpainted update
//! (`paint_skip_tests.rs`, `paint_skip_reach_tests.rs`): 200 rows
//! painted, then 50 shown among them, one after every fourth, in a list
//! whose view is 100 px tall. A row is a box, a cell and a text. Every
//! update is also held to a paint of every box (`paint_skip_check.rs`).

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::painted::Painted;
use crate::update::Viewport;

const VIEWPORT: Viewport = Viewport {
    width: 200.0,
    height: 200.0,
    scale: 1.0,
};

pub(crate) const ROW_HEIGHT: f32 = 40.0;

const CSS: &str = "body { margin: 0; } \
    .list { width: 200px; height: 100px; overflow: auto; } .tall { height: 200px; } \
    .nest { overflow: auto; height: 150px; } \
    .card { overflow: hidden; border-radius: 12px; background-color: #fff; } \
    .row { position: relative; height: 40px; background-color: #eee; } \
    .cell { padding: 4px; font-size: 10px; } .edited { background-color: #fc0; } \
    .glow { box-shadow: 0 -1900px 10px 20px #f00; } \
    .ring { outline: 3px solid #00f; outline-offset: 1900px; } \
    .high { position: absolute; top: -1900px; width: 9px; height: 9px; background-color: #f00; } \
    .raised { position: absolute; z-index: 2; top: 0; width: 9px; height: 9px; background-color: #0f0; } \
    .hidden { visibility: hidden; } \
    .cut { overflow: hidden; width: 50px; height: 20px; } \
    .aside { position: absolute; width: 1px; height: 1px; }";

pub(crate) struct Page {
    pub(crate) doc: Document,
    pub(crate) list: NodeId,
    pub(crate) card: NodeId,
    pub(crate) kept: Vec<NodeId>,
    pub(crate) shown: Vec<NodeId>,
}

pub(crate) fn element(doc: &mut Document, parent: NodeId, class: &str) -> NodeId {
    let node = doc.create_element("div");
    doc.set_attribute(node, "class", class);
    doc.append(parent, node);
    node
}

/// A row of `class` before `before`, or last, not updated.
fn row(doc: &mut Document, card: NodeId, before: Option<NodeId>, class: &str) -> NodeId {
    let row = doc.create_element("div");
    doc.set_attribute(row, "class", class);
    doc.insert_before(card, row, before);
    let cell = element(doc, row, "cell");
    let label = doc.create_text("row");
    doc.append(cell, label);
    row
}

/// The page with the 200 rows painted, its list inside `nests` more
/// scroll containers.
pub(crate) fn painted_page(nests: usize) -> Page {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_stylesheet("t.css", CSS).expect("parses");
    let mut outer = doc.body();
    for _ in 0..nests {
        outer = element(&mut doc, outer, "nest");
    }
    let list = element(&mut doc, outer, "list");
    let card = element(&mut doc, list, "card");
    let kept = (0..200).map(|_| row(&mut doc, card, None, "row")).collect();
    let mut page = Page {
        doc,
        list,
        card,
        kept,
        shown: Vec::new(),
    };
    page.painted();
    page
}

/// The page with its 50 rows of `class` shown.
pub(crate) fn shown(class: &str) -> Page {
    let mut page = painted_page(0);
    page.insert(class);
    page.painted();
    page
}

impl Page {
    /// Puts 50 rows of `class` in, not updated.
    pub(crate) fn insert(&mut self, class: &str) {
        let befores: Vec<NodeId> = self.kept.iter().skip(3).step_by(4).copied().collect();
        let (doc, card) = (&mut self.doc, self.card);
        let rows = befores
            .into_iter()
            .map(|at| row(doc, card, Some(at), class));
        self.shown = rows.collect();
    }

    /// Puts `count` rows in after the rest, no two texts alike, not
    /// updated.
    pub(crate) fn append_labelled(&mut self, count: usize) {
        for at in 0..count {
            let row = row(&mut self.doc, self.card, None, "row");
            let label = self.label_of(row);
            self.doc.set_text(label, &format!("row {at}"));
        }
    }

    /// The text of `row`'s cell.
    pub(crate) fn label_of(&self, row: NodeId) -> NodeId {
        let cell = self.doc.children(row)[0];
        self.doc.children(cell)[0]
    }

    /// Updates; how many boxes it painted.
    pub(crate) fn painted(&mut self) -> usize {
        self.doc.update(VIEWPORT).expect("updates");
        self.doc.update_counts().boxes_painted
    }

    /// Updates; why it was refused, if it was.
    pub(crate) fn refusal(&mut self) -> Option<String> {
        let updated = self.doc.update(VIEWPORT);
        updated.err().map(|refused| format!("{refused:?}"))
    }

    pub(crate) fn last(&self) -> &Painted {
        self.doc.painted().expect("updated")
    }

    /// How many boxes the last update holds unpainted.
    pub(crate) fn unpainted(&self) -> usize {
        crate::paint_skip_check::exactly(self.last()).map_or(0, |slots| slots.len())
    }

    /// Scrolls the list to `rows` rows down, not updated.
    pub(crate) fn scroll_to_row(&mut self, rows: f32) {
        let y = rows * ROW_HEIGHT;
        assert!(self.doc.scroll_to(self.list, [0.0, y]), "scrolls");
    }
}
