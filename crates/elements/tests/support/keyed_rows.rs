//! A keyed `{for}` of rows under body, for the tests of what removing
//! rows keeps and frees (`keyed_removal_lifecycle.rs`,
//! `keyed_removal_storage.rs`). Each row, `div.row > (div.cell > text,
//! input.field)`, logs its cleanup and each run of its effect on `tick`.

use std::cell::RefCell;
use std::rc::Rc;

use vapors_dom::blocks::keyed;
use vapors_dom::{Dom, NodeId, Root};
use vapors_elements::Document;
use vapors_signals::{Effect, Signal, on_cleanup};

use super::narrow_list::{ROWS, VIEW};
use super::{document, element, text};

type Shared = Rc<RefCell<Document>>;
pub type Log = Rc<RefCell<Vec<String>>>;

/// A text field needs a width (vapors refuses `auto` on one), and the
/// list's `:focus-within` moves its rows down 10px, so a test reads it
/// through layout.
const FIELDS: &str = ".field { width: 6em; } .list:focus-within { padding-top: 10px; }";

/// The page, updated once, with an empty log.
pub struct Page {
    pub doc: Shared,
    pub items: Signal<Vec<u32>>,
    pub tick: Signal<u32>,
    pub log: Log,
    pub list: NodeId,
}

fn row(
    doc: &Shared,
    parent: NodeId,
    before: Option<NodeId>,
    item: u32,
    tick: Signal<u32>,
    log: &Log,
) -> Vec<Root> {
    let node = {
        let mut doc = doc.borrow_mut();
        let node = doc.create_element("div");
        doc.set_attribute(node, "class", "row");
        doc.set_attribute(node, "data-key", &item.to_string());
        doc.insert_before(parent, node, before);
        let cell = element(&mut doc, node, "div", "cell");
        text(&mut doc, cell, &format!("row {item}"));
        element(&mut doc, node, "input", "field");
        node
    };
    let (cleaned, ran) = (Rc::clone(log), Rc::clone(log));
    on_cleanup(move || cleaned.borrow_mut().push(format!("cleanup {item}")));
    Effect::new(move || {
        let at = tick.get();
        ran.borrow_mut().push(format!("effect {item} {at}"));
    });
    vec![Root::Node(node)]
}

/// The list's element and the empty anchor after its last row.
fn list(doc: &Shared) -> (NodeId, NodeId) {
    let mut doc = doc.borrow_mut();
    let body = doc.body();
    let list = element(&mut doc, body, "div", "list");
    let anchor = doc.create_text("");
    doc.append(list, anchor);
    doc.add_stylesheet("rows.css", ROWS).expect("parses");
    doc.add_stylesheet("fields.css", FIELDS).expect("parses");
    (list, anchor)
}

/// A page of a row for each of `first`, under the current owner.
pub fn page(first: Vec<u32>) -> Page {
    let doc = Rc::new(RefCell::new(document()));
    let (list, anchor) = list(&doc);
    let (items, tick) = (Signal::new(first), Signal::new(0));
    let log: Log = Rc::default();
    let built = Rc::clone(&log);
    let source = move || items.get().into_iter().map(|item| (item, item)).collect();
    let rows = move |doc: &Shared, parent, before, _: Signal<usize>, item: Signal<u32>| {
        row(doc, parent, before, item.get_untracked(), tick, &built)
    };
    keyed(&doc, list, anchor, "keyed_rows.wisp:1:1", source, rows);
    doc.borrow_mut().update(VIEW()).expect("updates");
    log.borrow_mut().clear();
    Page {
        doc,
        items,
        tick,
        log,
        list,
    }
}

impl Page {
    /// Each row's key and root, in order.
    pub fn rows(&self) -> Vec<(u32, NodeId)> {
        let doc = self.doc.borrow();
        doc.children(self.list)
            .into_iter()
            .filter_map(|node| Some((doc.attribute(node, "data-key")?.parse().ok()?, node)))
            .collect()
    }

    /// What the rows logged since the last call, sorted.
    pub fn logged(&self) -> Vec<String> {
        let mut log = std::mem::take(&mut *self.log.borrow_mut());
        log.sort();
        log
    }

    /// The top of `node`'s border box after an update.
    pub fn top(&self, node: NodeId) -> f32 {
        let mut doc = self.doc.borrow_mut();
        doc.update(VIEW()).expect("updates");
        doc.painted()
            .and_then(|p| p.border_box(node))
            .expect("laid out")
            .y
    }

    /// The text field of the row `root`.
    pub fn field(&self, root: NodeId) -> NodeId {
        self.doc.borrow().children(root)[1]
    }
}
