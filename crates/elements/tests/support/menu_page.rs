//! A rows page with a bar above the rows holding an anchor, under which
//! a menu is put in and taken out, as gui-bench's Export menu is: the
//! cases of `docs/plans/splice-d-stacked.md`. The menu is absolutely
//! positioned with `z-index: 1`, its anchor absolutely positioned and its
//! containing block. Classes on the page, the bar, the anchor, the menu
//! and its items give each fallback case.

use vapors_dom::{Dom, NodeId};

use super::basics::{element, text};
use super::rows_page::RowsPage;
use super::splice_page::{page as rows, updated};

const CSS: &str = ".bar { position: relative; height: 40px; } \
    .bar.scroller { overflow: scroll; } \
    .bar.context { z-index: 2; } \
    .anchor { display: flex; position: absolute; left: 200px; top: 4px; width: 96px; height: 30px; } \
    .anchor.static { position: static; } \
    .menu { position: absolute; left: 0; top: 34px; z-index: 1; width: 160px; \
        background-color: #fff; } \
    .menu.flat { z-index: 0; } \
    .menu.auto { z-index: auto; } \
    .menu.below { z-index: -1; } \
    .menu.fixed { position: fixed; } \
    .menu.relative { position: relative; } \
    .menu.scrolling { overflow: scroll; height: 30px; } \
    .item { height: 20px; } \
    .item.positioned { position: relative; } \
    .row.equal { position: relative; z-index: 1; } \
    .row.higher { position: relative; z-index: 3; }";

/// The page and its anchor.
pub struct MenuPage {
    pub rows: RowsPage,
    pub bar: NodeId,
    pub anchor: NodeId,
}

/// Where a menu's first item lies: inside the menu, over the rows.
pub const ITEM_POINT: [f32; 2] = [210.0, 50.0];

/// `count` rows below a bar, with `classes` (target, class) set before
/// the first update: target `bar`, `anchor` or a row's index.
pub fn menu_page(count: usize, classes: &[(&str, &str)]) -> MenuPage {
    let rows = rows(count);
    let (bar, anchor) = {
        let mut doc = rows.doc.borrow_mut();
        doc.add_stylesheet("menu.css", CSS).expect("parses");
        let body = doc.body();
        let bar = doc.create_element("div");
        doc.set_attribute(bar, "class", "bar");
        doc.insert_before(body, bar, Some(rows.rows[0].element));
        let anchor = element(&mut doc, bar, "div", "anchor");
        let button = element(&mut doc, anchor, "button", "");
        text(&mut doc, button, "Export");
        (bar, anchor)
    };
    let page = MenuPage { rows, bar, anchor };
    for (target, class) in classes {
        page.add_class(target, class);
    }
    updated(&page.rows);
    page
}

impl MenuPage {
    fn add_class(&self, target: &str, class: &str) {
        let mut doc = self.rows.doc.borrow_mut();
        let node = match target {
            "bar" => self.bar,
            "anchor" => self.anchor,
            row => self.rows.rows[row.parse::<usize>().expect("a row index")].element,
        };
        let had = doc.attribute(node, "class").unwrap_or_default().to_owned();
        doc.set_attribute(node, "class", format!("{had} {class}").trim());
    }

    /// A menu of four items with `class`, put under the anchor; the
    /// classes of its items are `item_class`.
    pub fn open(&self, class: &str, item_class: &str) -> NodeId {
        let mut doc = self.rows.doc.borrow_mut();
        let menu = element(&mut doc, self.anchor, "div", format!("menu {class}").trim());
        for label in ["CSV", "JSON", "PDF", "PNG"] {
            let item = element(&mut doc, menu, "div", format!("item {item_class}").trim());
            text(&mut doc, item, label);
        }
        menu
    }

    /// `menu` taken out.
    pub fn close(&self, menu: NodeId) {
        self.rows.doc.borrow_mut().remove(menu);
    }
}
