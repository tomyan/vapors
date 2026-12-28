//! A keyed `{for}` of rows on a holding `Document`, whose list's lane is
//! dropped when a removal builds the list again, and what each step
//! shows, compared with the same rows on a page built fresh.
//!
//! Each row is `div.row > (div.cell > text, input.field)`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use vapors_dom::blocks::keyed;
use vapors_dom::{Dom, NodeId, Root};
use vapors_elements::Document;
use vapors_signals::{Owner, Signal};

use super::narrow_list::{ROWS, VIEW};
use super::oracle::assert_matches_full;
use super::{document, element, text};

type Shared = Rc<RefCell<Document>>;

/// Sibling-reaching rules, so a removal restyles the rows it leaves and
/// the list is built again, and the list's `:focus-within` moving its
/// rows 10px down.
const CSS: &str = ".field { width: 6em; } .list:focus-within { padding-top: 10px; } \
                   .row:nth-child(3n) { height: 24px; } .row + .row { margin-top: 1px; }";

/// One step of a scenario: what it does to the page.
pub enum Step {
    /// Sets the items; `update` then updates once.
    Items(Vec<u32>, bool),
    /// Focuses the field of the row with this key.
    Focus(u32),
    /// Drops everything held (`Document::reclaim`).
    Drain,
}

/// What a step left: the rows' keys, each row's top, and the key of the
/// row holding focus.
#[derive(Debug, PartialEq)]
pub struct Shown {
    rows: Vec<u32>,
    tops: Vec<Option<f32>>,
    focus: Option<u32>,
}

impl Shown {
    /// The key of the row holding focus.
    pub fn focus(&self) -> Option<u32> {
        self.focus
    }
}

struct Page {
    doc: Shared,
    items: Signal<Vec<u32>>,
    list: NodeId,
    /// Updates since the page was built that built an element again
    /// rather than edit its children (`children_edits_declined`).
    rebuilt: Cell<usize>,
}

fn row(doc: &Shared, (parent, before): (NodeId, Option<NodeId>), item: u32) -> Vec<Root> {
    let mut doc = doc.borrow_mut();
    let node = doc.create_element("div");
    doc.set_attribute(node, "class", "row");
    doc.set_attribute(node, "data-key", &item.to_string());
    doc.insert_before(parent, node, before);
    let cell = element(&mut doc, node, "div", "cell");
    text(&mut doc, cell, &format!("row {item}"));
    element(&mut doc, node, "input", "field");
    vec![Root::Node(node)]
}

fn page(first: Vec<u32>) -> Page {
    let doc = Rc::new(RefCell::new(document()));
    let (list, anchor) = {
        let mut doc = doc.borrow_mut();
        doc.hold_freed(true);
        let body = doc.body();
        let list = element(&mut doc, body, "div", "list");
        let anchor = doc.create_text("");
        doc.append(list, anchor);
        doc.add_stylesheet("rows.css", ROWS).expect("parses");
        doc.add_stylesheet("freed.css", CSS).expect("parses");
        (list, anchor)
    };
    let items = Signal::new(first);
    let source = move || items.get().into_iter().map(|item| (item, item)).collect();
    let rows = |doc: &Shared, parent, before, _: Signal<usize>, item: Signal<u32>| {
        row(doc, (parent, before), item.get_untracked())
    };
    keyed(&doc, list, anchor, "freed_lane.wisp:1:1", source, rows);
    doc.borrow_mut().update(VIEW()).expect("updates");
    Page {
        doc,
        items,
        list,
        rebuilt: Cell::new(0),
    }
}

impl Page {
    fn act(&self, step: &Step) {
        match step {
            Step::Items(items, update) => {
                self.items.set(items.clone());
                if *update {
                    self.update();
                }
            }
            Step::Focus(key) => self.focus(*key),
            Step::Drain => while self.doc.borrow_mut().reclaim(64) {},
        }
    }

    fn update(&self) {
        let mut doc = self.doc.borrow_mut();
        doc.update(VIEW()).expect("updates");
        let declined = doc.update_counts().children_edits_declined;
        self.rebuilt
            .set(self.rebuilt.get() + usize::from(declined > 0));
    }

    fn focus(&self, key: u32) {
        let root = self.rows().into_iter().find(|(k, _)| *k == key);
        let root = root.unwrap_or_else(|| panic!("no row with key {key}")).1;
        let field = self.doc.borrow().children(root)[1];
        Document::focus(&self.doc, Some(field));
    }

    fn rows(&self) -> Vec<(u32, NodeId)> {
        let doc = self.doc.borrow();
        let keyed = doc.children(self.list).into_iter();
        keyed
            .filter_map(|node| Some((doc.attribute(node, "data-key")?.parse().ok()?, node)))
            .collect()
    }

    /// What the page shows, updated.
    fn shown(&self) -> Shown {
        let rows = self.rows();
        self.update();
        let doc = self.doc.borrow();
        let painted = doc.painted().expect("painted");
        let tops = rows
            .iter()
            .map(|&(_, node)| painted.border_box(node).map(|b| b.y))
            .collect();
        let focused = doc.active_element().and_then(|field| doc.parent(field));
        let focus = rows
            .iter()
            .find(|(_, node)| Some(*node) == focused)
            .map(|(key, _)| *key);
        let rows = rows.into_iter().map(|(key, _)| key).collect();
        Shown { rows, tops, focus }
    }
}

/// What a page built fresh with `shown`'s rows and focus shows.
fn fresh(shown: &Shown) -> Shown {
    let page = page(shown.rows.clone());
    if let Some(key) = shown.focus {
        page.focus(key);
    }
    page.shown()
}

/// Lifecycle after a step: every row in both lists kept its node, and
/// every row only in `earlier` is gone from the document.
fn assert_identity(doc: &Document, earlier: &[(u32, NodeId)], now: &[(u32, NodeId)], step: usize) {
    for (key, node) in earlier {
        match now.iter().find(|(k, _)| k == key) {
            Some((_, kept)) => assert_eq!(kept, node, "step {step}: row {key} kept its node"),
            None => assert!(
                !doc.contains(*node),
                "step {step}: removed row {key} is stale"
            ),
        }
    }
}

/// Runs `steps` from rows `first`; after each, the page shows what one
/// built fresh shows, and its rows kept or dropped their nodes; at the
/// end, the incremental result matches a full one, and some update built
/// an element again (on this page, only the list's children change, so
/// the list, dropping its lane). What each step showed.
pub fn run(first: Vec<u32>, steps: &[Step]) -> Vec<Shown> {
    let owner = Owner::new();
    owner.set();
    let page = page(first);
    let mut earlier = page.rows();
    let shown = (steps.iter().enumerate())
        .map(|(index, step)| {
            page.act(step);
            let now = page.rows();
            assert_identity(&page.doc.borrow(), &earlier, &now, index);
            earlier = now;
            let shown = page.shown();
            assert_eq!(
                shown,
                fresh(&shown),
                "step {index}: left the page, right a fresh one"
            );
            shown
        })
        .collect();
    assert!(
        page.rebuilt.get() > 0,
        "no update built an element again rather than edit its children \
         (children_edits_declined), so the steps may no longer reach Placed::drop_lanes; \
         reproduce with `cargo nextest run -p vapors-elements freed_lane_starts`"
    );
    assert_matches_full(&page.doc, VIEW(), "the last step");
    owner.dispose();
    shown
}
