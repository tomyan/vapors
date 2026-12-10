//! Pages for the lane band tests (entry 321, slice 5): a header, then a
//! framed list of rows that clips its content with rounded corners, as
//! the dashboard's orders card does, then a sibling after it, under
//! body or under a scroll container; and reading an update's damage.

use std::cell::RefCell;
use std::rc::Rc;

use vapors_dom::{Dom, NodeId};
use vapors_elements::{Document, UpdateCounts, Viewport};
use vapors_scene::Rect;

use super::narrow_list::{ROWS, row};
use super::{document, element, viewport};

/// The list hides its overflow and rounds its corners.
pub const CLIPPED: &str = ".list { overflow: hidden; border-radius: 12px; }";
/// The list's own ink at every edge: background, border and shadow.
pub const INKED: &str = ".list { background-color: #fff; border: 1px solid #ccc; \
    box-shadow: 0 4px 12px #0003; }";
/// The list's rows 2px tall, so a list of 100 ends in the view and the
/// sibling after it shows.
pub const SHORT_ROWS: &str = ".row { height: 2px; }";
/// The header, the list and the sibling in a scroll container the
/// viewport's height.
pub const SCROLLED: &str = ".scroller { overflow-y: auto; height: 300px; }";

pub fn view() -> Viewport {
    viewport(400.0, 300.0)
}

/// The page's nodes.
pub struct BandPage {
    pub doc: Rc<RefCell<Document>>,
    pub head: NodeId,
    pub list: NodeId,
    pub rows: Vec<NodeId>,
    pub after: NodeId,
    pub scroller: Option<NodeId>,
}

/// `div.head`, `div.list` of `count` rows and `div.after` under body,
/// or under `div.scroller` when `in_scroller`, styled by `css` besides the
/// rows, updated once.
pub fn band_page(count: usize, css: &str, in_scroller: bool) -> BandPage {
    let mut doc = document();
    let body = doc.body();
    let scroller = in_scroller.then(|| element(&mut doc, body, "div", "scroller"));
    let parent = scroller.unwrap_or(body);
    let head = element(&mut doc, parent, "div", "head");
    let list = element(&mut doc, parent, "div", "list");
    let rows = (0..count)
        .map(|index| {
            let node = row(&mut doc, &format!("row {index}"));
            doc.append(list, node);
            node
        })
        .collect();
    let after = element(&mut doc, parent, "div", "after");
    let sheet = format!(
        "body {{ margin: 0; }} .head {{ height: 40px; }} .after {{ height: 30px; \
         background-color: #00f; }} {ROWS} {css}"
    );
    doc.add_stylesheet("band.css", &sheet).expect("parses");
    doc.update(view()).expect("updates");
    BandPage {
        doc: Rc::new(RefCell::new(doc)),
        head,
        list,
        rows,
        after,
        scroller,
    }
}

impl BandPage {
    /// The paint's revision now.
    pub fn revision(&self) -> u64 {
        self.doc.borrow().painted().expect("painted").revision()
    }

    /// Updates after `edit`; the counts and the damage since `drawn`,
    /// the revision before.
    pub fn edited(&self, edit: impl FnOnce(&Self)) -> (UpdateCounts, Option<Vec<Rect>>) {
        let drawn = self.revision();
        edit(self);
        let mut doc = self.doc.borrow_mut();
        doc.update(view()).expect("updates");
        let damage = doc.painted().expect("painted").damage_since(drawn);
        (doc.update_counts(), damage.map(<[Rect]>::to_vec))
    }

    /// `node`'s border box on the page, in device pixels (scale 1).
    pub fn device_box(&self, node: NodeId) -> Rect {
        let doc = self.doc.borrow();
        let b = doc
            .painted()
            .expect("painted")
            .border_box(node)
            .expect("a box");
        Rect::new(b.x, b.y, b.x + b.width, b.y + b.height)
    }

    /// Puts a new row in before row `at`.
    pub fn insert_at(&self, at: usize) -> NodeId {
        let mut doc = self.doc.borrow_mut();
        let node = row(&mut doc, "new");
        doc.insert_before(self.list, node, Some(self.rows[at]));
        node
    }
}

/// Whether one of `rects` holds `area`.
pub fn covered(rects: &[Rect], area: Rect) -> bool {
    rects.iter().any(|r| {
        r.left <= area.left && r.top <= area.top && r.right >= area.right && r.bottom >= area.bottom
    })
}
