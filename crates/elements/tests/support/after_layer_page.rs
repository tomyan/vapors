//! A rows page with a group of owners above the rows: relatively
//! positioned boxes (auto layers) under which positioned cells are put
//! in with no kept layer after them, as a compact row's cells arrive
//! when it leaves the compact form. The order splice places them after
//! the layer before them (`order_splice_previous.rs`), or declines.
//! Classes on the owners and their children give each case.

use vapors_dom::{Dom, NodeId};

use super::basics::element;
use super::rows_page::RowsPage;
use super::splice_page::{page as rows, updated};

const CSS: &str = ".group { display: flex; width: 600px; height: 60px; } \
    .group.scroller { overflow: auto; height: 40px; } \
    .owner { position: relative; display: flex; flex: none; width: 120px; height: 30px; } \
    .owner.static { position: static; } \
    .owner.raised { z-index: 1; } \
    .owner.flat { z-index: 0; } \
    .owner.sunk { z-index: -1; } \
    .owner.scrolls { overflow: auto; } \
    .cell { position: relative; flex: none; width: 20px; height: 10px; \
        background-color: #6366f1; } \
    .cell:hover { background-color: #f43f5e; } \
    .cell.abs { position: absolute; left: 60px; top: 12px; } \
    .cell.raised { z-index: 1; } \
    .cell.scrolls { position: static; overflow: auto; width: 20px; height: 10px; } \
    .cell.scrolls.positioned { position: relative; } \
    .note { flex: none; width: 16px; height: 10px; background-color: #e5e7eb; } \
    .pin { position: absolute; left: 2px; top: 2px; width: 4px; height: 4px; \
        background-color: #111827; }";

/// The page: its rows and the group's owners.
pub struct AfterLayerPage {
    pub rows: RowsPage,
    pub owners: Vec<NodeId>,
}

/// One row below a group of owners, one for each of `owners`, its class
/// added; `group` is added to the group's class. Updated once.
pub fn after_layer_page(owners: &[&str], group: &str) -> AfterLayerPage {
    let rows = rows(1);
    let owners = {
        let mut doc = rows.doc.borrow_mut();
        doc.add_stylesheet("after.css", CSS).expect("parses");
        let body = doc.body();
        let group_node = doc.create_element("div");
        doc.set_attribute(group_node, "class", format!("group {group}").trim());
        doc.insert_before(body, group_node, Some(rows.rows[0].element));
        owners
            .iter()
            .map(|class| element(&mut doc, group_node, "div", format!("owner {class}").trim()))
            .collect()
    };
    let page = AfterLayerPage { rows, owners };
    updated(&page.rows);
    page
}

impl AfterLayerPage {
    /// An element with `class` appended to `parent`.
    pub fn add(&self, parent: NodeId, class: &str) -> NodeId {
        element(&mut self.rows.doc.borrow_mut(), parent, "div", class)
    }

    /// `count` cells with `class` appended to owner `owner`.
    pub fn cells(&self, owner: usize, count: usize, class: &str) -> Vec<NodeId> {
        let class = format!("cell {class}");
        let parent = self.owners[owner];
        (0..count).map(|_| self.add(parent, class.trim())).collect()
    }

    /// A cell with `class` put in before `before`, under its parent.
    pub fn cell_before(&self, before: NodeId, class: &str) -> NodeId {
        let mut doc = self.rows.doc.borrow_mut();
        let parent = doc.parent(before).expect("a parent");
        let cell = doc.create_element("div");
        doc.set_attribute(cell, "class", format!("cell {class}").trim());
        doc.insert_before(parent, cell, Some(before));
        cell
    }

    /// `nodes` taken out.
    pub fn take(&self, nodes: &[NodeId]) {
        let mut doc = self.rows.doc.borrow_mut();
        for &node in nodes {
            doc.remove(node);
        }
    }
}
