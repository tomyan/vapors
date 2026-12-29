//! A page whose off-screen rows are deferred against the same page with
//! every box built: after each step, everything a reader can ask of the
//! two is equal. The pages are built by the same calls, so a node has
//! the same id in both.

use std::cell::RefCell;
use std::rc::Rc;

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::update::Viewport;

#[path = "row_defer_a11y_tests.rs"]
mod a11y;
#[path = "row_defer_hover_tests.rs"]
mod hover;
#[path = "row_defer_nested_tests.rs"]
mod nested;
#[cfg(feature = "e712-node-free")]
#[path = "row_defer_node_free_tests.rs"]
mod node_free;
#[path = "row_defer_own_clip_tests.rs"]
mod own_clip;
#[path = "row_defer_passes_tests.rs"]
mod passes;
#[path = "row_defer_readers_tests.rs"]
mod readers;
#[path = "row_defer_refused_tests.rs"]
mod refused;
#[path = "row_defer_rules_tests.rs"]
mod rules;
#[path = "row_defer_sizes_tests.rs"]
mod sizes;
#[path = "row_defer_splice_tests.rs"]
mod splice;
#[path = "row_defer_steps_tests.rs"]
mod steps;
#[path = "row_defer_window_tests.rs"]
mod window;

const FIX: &str = "a deferred row must change nothing a full build shows (row_defer.rs); \
    reproduce: cargo test -p vapors-elements row_defer";

const VIEWPORT: Viewport = Viewport {
    width: 400.0,
    height: 240.0,
    scale: 1.0,
};
const ROWS: usize = 60;

const CSS: &str = "
    .scroller { height: 220px; overflow-y: auto; }
    .list { overflow: hidden; }
    .row { position: relative; height: 40px; box-sizing: border-box; border-bottom: 1px solid #ccc; }
    .cell { position: absolute; top: 0; height: 39px; display: flex; align-items: center; font-size: 12px; }
    .a { left: 4px; } .b { left: 120px; } .wide { left: 380px; width: 300px; }
    .tall { height: 80px; } .hidden { visibility: hidden; }
    .pill { padding: 2px 6px; border: 3px solid #999; margin-left: 5px; }
";

type Rect = Option<[f32; 4]>;

struct Page {
    doc: Rc<RefCell<Document>>,
    scroller: NodeId,
    list: NodeId,
    rows: Vec<NodeId>,
}

fn element(doc: &mut Document, parent: NodeId, class: &str, text: Option<&str>) -> NodeId {
    let node = doc.create_element("div");
    doc.set_attribute(node, "class", class);
    doc.append(parent, node);
    if let Some(text) = text {
        let text = doc.create_text(text);
        doc.append(node, text);
    }
    node
}

fn row(doc: &mut Document, list: NodeId, index: usize) -> NodeId {
    let row = element(doc, list, "row", None);
    element(doc, row, "cell a", Some(&format!("#{index}")));
    element(doc, row, "cell b", Some("Alice Baker"));
    let wide = element(doc, row, "cell wide", None);
    element(doc, wide, "pill", Some("pastedge"));
    row
}

/// The page with every box built (`defer` false) or its off-screen rows
/// deferred.
fn page(defer: bool) -> Page {
    page_of(defer, CSS, row)
}

fn page_of(defer: bool, css: &str, row: fn(&mut Document, NodeId, usize) -> NodeId) -> Page {
    page_at(VIEWPORT, ROWS, defer, css, row)
}

/// A page of `count` rows, first updated in `viewport`.
fn page_at(
    viewport: Viewport,
    count: usize,
    defer: bool,
    css: &str,
    row: fn(&mut Document, NodeId, usize) -> NodeId,
) -> Page {
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let scroller = element(&mut doc, body, "scroller", None);
    let list = element(&mut doc, scroller, "list", None);
    let rows = (0..count).map(|index| row(&mut doc, list, index)).collect();
    doc.add_stylesheet("page.css", css).expect("parses");
    doc.defer_rows(defer);
    doc.update(viewport).expect("updates");
    Page {
        doc: Rc::new(RefCell::new(doc)),
        scroller,
        list,
        rows,
    }
}

fn rect(doc: &Document, node: NodeId) -> Rect {
    let found = doc.painted()?.border_box(node)?;
    Some([found.x, found.y, found.width, found.height])
}

fn under(doc: &Document, node: NodeId, into: &mut Vec<NodeId>) {
    for child in doc.children(node) {
        into.push(child);
        under(doc, child, into);
    }
}

/// What the paint answers of one node: its border box, its padding
/// box's corner, and whether it is drawn.
type Asked = (Rect, Option<[f32; 2]>, bool);

fn asked(doc: &Document, node: NodeId) -> Asked {
    let painted = doc.painted().expect("updated");
    let visible = painted.is_visible(node);
    (rect(doc, node), painted.padding_origin(node), visible)
}

/// What a reader of the page can observe.
#[derive(Debug, PartialEq)]
struct Seen {
    offset: Option<[f32; 2]>,
    list: Asked,
    /// Each row and every node under it, in tree order.
    rows: Vec<Vec<Asked>>,
    /// The node hit at each point of a grid over the viewport.
    hits: Vec<Option<NodeId>>,
    hovered: Option<NodeId>,
    focused: Option<(NodeId, Asked)>,
}

fn seen(page: &Page) -> Seen {
    seen_at(VIEWPORT, page)
}

/// A grid of points 10 px apart over `viewport`, from its corner.
fn grid(viewport: Viewport) -> impl Iterator<Item = [f32; 2]> {
    let steps = |length: f32| {
        (0..)
            .map(|i: u16| f32::from(i) * 10.0)
            .take_while(move |at| *at < length)
    };
    steps(viewport.height).flat_map(move |y| steps(viewport.width).map(move |x| [x, y]))
}

fn seen_at(viewport: Viewport, page: &Page) -> Seen {
    let doc = page.doc.borrow();
    let painted = doc.painted().expect("updated");
    let members = |row: &NodeId| {
        let mut nodes = vec![*row];
        under(&doc, *row, &mut nodes);
        nodes.iter().map(|node| asked(&doc, *node)).collect()
    };
    Seen {
        offset: doc.scroll_offset(page.scroller),
        list: asked(&doc, page.list),
        rows: page.rows.iter().map(members).collect(),
        hits: grid(viewport).map(|point| painted.hit(point)).collect(),
        hovered: doc.pointer.hovered,
        focused: doc.focused.map(|node| (node, asked(&doc, node))),
    }
}

/// Runs `step` on both pages, updates them, and requires they show the same.
fn both(full: &mut Page, skip: &mut Page, name: &str, step: impl Fn(&mut Page)) {
    both_at(VIEWPORT, full, skip, name, step);
}

fn both_at(
    viewport: Viewport,
    full: &mut Page,
    skip: &mut Page,
    name: &str,
    step: impl Fn(&mut Page),
) {
    for page in [&mut *full, &mut *skip] {
        step(page);
        page.doc.borrow_mut().update(viewport).expect("updates");
    }
    assert_same(viewport, full, skip, name);
}

/// Refuses a difference between the two pages, naming the first part
/// that differs.
fn assert_same(viewport: Viewport, full: &Page, skip: &Page, name: &str) {
    let (full, skip) = (seen_at(viewport, full), seen_at(viewport, skip));
    assert_eq!(
        full.offset, skip.offset,
        "scroll offset after {name}; {FIX}"
    );
    assert_eq!(full.list, skip.list, "the list after {name}; {FIX}");
    for (place, (full, skip)) in full.rows.iter().zip(&skip.rows).enumerate() {
        assert_eq!(
            full, skip,
            "row {place} and the nodes under it after {name}; {FIX}"
        );
    }
    assert_eq!(full, skip, "after {name}; {FIX}");
}

fn deferred(page: &Page) -> usize {
    page.doc.borrow().deferred_rows()
}

fn text_of(page: &Page, row: usize, cell: usize) -> NodeId {
    let doc = page.doc.borrow();
    let cell = doc.children(page.rows[row])[cell];
    doc.children(cell)[0]
}

fn scroll(page: &Page, y: f32) {
    page.doc.borrow_mut().scroll_to(page.scroller, [0.0, y]);
}
