//! A rows page with a plot above the rows, as gui-bench's chart is: the
//! plot holds relatively positioned slots, and each slot a kept bar,
//! absolutely positioned with `z-index: auto`. The order splice cases
//! of positioned boxes with `z-index: auto` (`order_splice_layers.rs`)
//! put bars in before a slot's kept bar, or take them out, in several
//! slots in one update. Classes on the slots and the bars give each
//! decline.

use vapors_dom::{Dom, NodeId};

use super::basics::element;
use super::rows_page::RowsPage;
use super::splice_page::{page as rows, updated};

const CSS: &str = ".plot { position: relative; display: flex; width: 600px; height: 100px; } \
    .slot { position: relative; flex: none; width: 40px; height: 100px; } \
    .slot.static { position: static; } \
    .slot.scroller { overflow: scroll; } \
    .bar { position: absolute; bottom: 0; left: 4px; width: 8px; height: 40px; \
        background-color: #6366f1; } \
    .bar.kept { left: 20px; background-color: #c7d2fe; } \
    .bar.relative { position: relative; display: block; } \
    .bar.flat { z-index: 0; } \
    .bar.fixed { position: fixed; } \
    .bar.scrolling { overflow: scroll; } \
    .pin { position: absolute; top: 0; left: 0; width: 4px; height: 4px; \
        background-color: #111827; } \
    .note { height: 10px; background-color: #f3f4f6; }";

/// The page: its rows, its plot and the plot's slots.
pub struct LayersPage {
    pub rows: RowsPage,
    pub plot: NodeId,
    pub slots: Vec<NodeId>,
}

/// `count` rows below a plot of `slots` slots, each holding one kept
/// bar; `classes` (slot index, class) are set on slots before the
/// first update.
pub fn layers_page(count: usize, slots: usize, classes: &[(usize, &str)]) -> LayersPage {
    let rows = rows(count);
    let (plot, slots) = {
        let mut doc = rows.doc.borrow_mut();
        doc.add_stylesheet("layers.css", CSS).expect("parses");
        let body = doc.body();
        let plot = doc.create_element("div");
        doc.set_attribute(plot, "class", "plot");
        doc.insert_before(body, plot, Some(rows.rows[0].element));
        let slots: Vec<NodeId> = (0..slots)
            .map(|index| {
                let class = classes
                    .iter()
                    .filter(|&&(at, _)| at == index)
                    .fold("slot".to_owned(), |all, (_, class)| {
                        format!("{all} {class}")
                    });
                let slot = element(&mut doc, plot, "div", &class);
                element(&mut doc, slot, "div", "bar kept");
                slot
            })
            .collect();
        (plot, slots)
    };
    let page = LayersPage { rows, plot, slots };
    updated(&page.rows);
    page
}

impl LayersPage {
    /// A bar with `class` put in slot `slot` before its first child, or
    /// appended when `last`.
    pub fn put(&self, slot: usize, class: &str, last: bool) -> NodeId {
        let mut doc = self.rows.doc.borrow_mut();
        let parent = self.slots[slot];
        let before = if last {
            None
        } else {
            doc.children(parent).first().copied()
        };
        let bar = doc.create_element("div");
        doc.set_attribute(bar, "class", format!("bar {class}").trim());
        doc.insert_before(parent, bar, before);
        bar
    }

    /// A bar put in before the kept bar of each of `slots`.
    pub fn put_in_each(&self, slots: &[usize], class: &str) -> Vec<NodeId> {
        slots
            .iter()
            .map(|&slot| self.put(slot, class, false))
            .collect()
    }

    /// An in-flow child with class `note` put under `parent`, last.
    pub fn note(&self, parent: NodeId) -> NodeId {
        let mut doc = self.rows.doc.borrow_mut();
        element(&mut doc, parent, "div", "note")
    }

    /// `nodes` taken out.
    pub fn take(&self, nodes: &[NodeId]) {
        let mut doc = self.rows.doc.borrow_mut();
        for &node in nodes {
            doc.remove(node);
        }
    }
}
