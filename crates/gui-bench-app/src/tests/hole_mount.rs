//! Mounting the E544 test pages on a `Document` and reading their rows.

use std::cell::RefCell;
use std::rc::Rc;

use vapors_dom::NodeId;
use vapors_elements::Document;
use vapors_signals::Signal;

use super::hole_pages::effect_rows::{EffectRows, EffectRowsProps};
use super::hole_pages::hole_rows::{HoleRows, HoleRowsProps};

/// A list of hole rows or control rows, with the signals that drive it.
pub(super) struct Mounted {
    pub dom: Rc<RefCell<Document>>,
    pub keys: Signal<Vec<usize>>,
    pub live: Signal<u32>,
    list: NodeId,
    _page: Box<dyn std::any::Any>,
}

/// A new `Document` and its body.
pub(super) fn document() -> (Rc<RefCell<Document>>, NodeId) {
    let dom = Rc::new(RefCell::new(Document::new(crate::fonts::system())));
    let body = dom.borrow().body();
    (dom, body)
}

impl Mounted {
    /// `HoleRows` with `keys`: holes set once beside holes with effects.
    pub(super) fn holes(keys: Vec<usize>) -> Mounted {
        let (dom, body) = document();
        let (keys, live) = (Signal::new(keys), Signal::new(0));
        let page = HoleRows::mount(&dom, body, HoleRowsProps { keys, live });
        Self::read(dom, body, keys, live, Box::new(page))
    }

    /// `EffectRows` with `keys`: the same text, every hole an effect.
    pub(super) fn effects(keys: Vec<usize>) -> Mounted {
        let (dom, body) = document();
        let (keys, live) = (Signal::new(keys), Signal::new(0));
        let page = EffectRows::mount(&dom, body, EffectRowsProps { keys, live });
        Self::read(dom, body, keys, live, Box::new(page))
    }

    fn read(
        dom: Rc<RefCell<Document>>,
        body: NodeId,
        keys: Signal<Vec<usize>>,
        live: Signal<u32>,
        page: Box<dyn std::any::Any>,
    ) -> Mounted {
        let list = elements(&dom.borrow(), body)[0];
        Mounted {
            dom,
            keys,
            live,
            list,
            _page: page,
        }
    }

    /// Each row's shown texts, in document order.
    pub(super) fn texts(&self) -> Vec<Vec<String>> {
        let dom = self.dom.borrow();
        let rows = elements(&dom, self.list);
        rows.iter().map(|&row| row_texts(&dom, row)).collect()
    }
}

/// The text of each child element of `row`, in order.
pub(super) fn row_texts(dom: &Document, row: NodeId) -> Vec<String> {
    let cells = elements(dom, row);
    cells.iter().map(|&cell| text_of(dom, cell)).collect()
}

/// The joined text of `node`'s text children.
fn text_of(dom: &Document, node: NodeId) -> String {
    let children = dom.children(node);
    children
        .iter()
        .filter_map(|&child| dom.text(child))
        .collect()
}

/// The element children of `parent`, leaving out the list's anchors.
pub(super) fn elements(dom: &Document, parent: NodeId) -> Vec<NodeId> {
    let children = dom.children(parent).into_iter();
    children.filter(|&child| dom.tag(child).is_some()).collect()
}
