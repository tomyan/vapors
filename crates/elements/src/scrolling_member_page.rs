//! The page the region member scroll tests read: an outer scroll
//! container around a list of rows, each row holding a region of one
//! rounded pill and a region of one text span, with regions off or on.

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::update::Viewport;

pub(super) const FIX: &str = "a scroll over a region member goes to its root's scroll chain (scrolling.rs `scroll_chain`); \
    reproduce: cargo nextest run -p vapors-elements scrolling::member_tests";

pub(super) const VIEWPORT: Viewport = Viewport {
    width: 400.0,
    height: 300.0,
    scale: 1.0,
};

/// An outer scroll container holding a spacer and an inner list of
/// rows, each row's cell a region of one rounded pill, as the bench
/// order row's status cell is.
const CSS: &str = "body { margin: 0 } .outer { height: 200px; overflow-y: auto } .spacer { height: 40px } \
    .tail { height: 300px } .list { height: 120px; overflow-y: auto } \
    .row { position: relative; height: 52px } \
    .cell { position: absolute; top: 0; left: 8px; height: 51px; display: flex; align-items: center; \
        font-size: 12px } \
    .num { position: absolute; top: 0; left: 200px; height: 51px; display: flex; align-items: center; \
        font-size: 14px } \
    .pill { height: 22px; padding: 0 10px; border-radius: 11px; display: flex; align-items: center; \
        background-color: #446; cursor: pointer }";

pub(super) struct Page {
    pub(super) doc: Document,
    pub(super) outer: NodeId,
    pub(super) list: NodeId,
    /// The first row, its cell and its pill.
    pub(super) row: NodeId,
    pub(super) cell: NodeId,
    pub(super) pill: NodeId,
    /// The last row's pill, below the list's view.
    pub(super) last: NodeId,
    /// The first row's number cell and its text span, square cornered.
    pub(super) number_cell: NodeId,
    pub(super) number: NodeId,
}

/// The page with regions off or on, updated.
pub(super) fn page(regions_off: bool) -> Page {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.boxes.regions_off = regions_off;
    let body = doc.body();
    let outer = element(&mut doc, body, "outer", None);
    element(&mut doc, outer, "spacer", None);
    let list = element(&mut doc, outer, "list", None);
    element(&mut doc, outer, "tail", None);
    let (mut first, mut last_pill) = (None, None);
    for at in 0..6 {
        let row = element(&mut doc, list, "row", None);
        let cell = element(&mut doc, row, "cell", None);
        let hint = doc.arena.get_mut(cell, "hint").element_mut();
        hint.expect("an element").region_hint = true;
        let pill = element(&mut doc, cell, "pill", Some(&format!("Shipped {at}")));
        let number_cell = element(&mut doc, row, "num", None);
        let hint = doc.arena.get_mut(number_cell, "hint").element_mut();
        hint.expect("an element").region_hint = true;
        let number = doc.create_element("span");
        doc.append(number_cell, number);
        let text = doc.create_text(&format!("#{at}0042"));
        doc.append(number, text);
        first.get_or_insert((row, cell, pill, number_cell, number));
        last_pill = Some(pill);
    }
    doc.add_stylesheet("page.css", CSS).expect("parses");
    doc.update(VIEWPORT).expect("updates");
    let (row, cell, pill, number_cell, number) = first.expect("six rows");
    Page {
        doc,
        outer,
        list,
        row,
        cell,
        pill,
        last: last_pill.expect("six rows"),
        number_cell,
        number,
    }
}

/// A div of `class` appended to `parent`, holding `text` when given.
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

/// The pages with regions off and on; on, the first cell stands as a
/// region with the pill its member.
pub(super) fn pages() -> [Page; 2] {
    let pages = [true, false].map(page);
    let on = &pages[1];
    assert_eq!(
        on.doc.boxes.region_root_of(on.pill),
        Some(on.cell),
        "the pill is a member; {FIX}"
    );
    let number_root = on.doc.boxes.region_root_of(on.number);
    assert_eq!(
        number_root,
        Some(on.number_cell),
        "the number is a member; {FIX}"
    );
    assert_eq!(
        pages[0].doc.boxes.region_root_of(pages[0].pill),
        None,
        "regions off: no member; {FIX}"
    );
    pages
}

/// The centre of the first row's pill's border box.
pub(super) fn pill_centre(page: &Page) -> [f32; 2] {
    centre(page, page.pill)
}

/// The centre of `node`'s border box.
pub(super) fn centre(page: &Page, node: NodeId) -> [f32; 2] {
    let rect = page.doc.painted().expect("painted").border_box(node);
    let rect = rect.expect("a border box");
    [rect.x + rect.width / 2.0, rect.y + rect.height / 2.0]
}

/// Where a scroll by `delta` over the first row's pill goes in `page`,
/// named as `outer`, `list` or none.
pub(super) fn target(page: &Page, delta: [f32; 2]) -> &'static str {
    target_over(page, page.pill, delta)
}

/// Where a scroll by `delta` over `member` goes in `page`.
pub(super) fn target_over(page: &Page, member: NodeId, delta: [f32; 2]) -> &'static str {
    let at = centre(page, member);
    let hit = page.doc.painted().expect("painted").hit(at);
    assert_eq!(hit, Some(member), "the member is under the wheel; {FIX}");
    match page.doc.scroll_target(at, delta) {
        Some(node) if node == page.list => "list",
        Some(node) if node == page.outer => "outer",
        Some(_) => "another element",
        None => "none",
    }
}

/// `write` applied to both pages, each updated again.
pub(super) fn both(pages: &mut [Page; 2], write: impl Fn(&mut Page)) {
    for page in pages.iter_mut() {
        write(page);
        page.doc.update(VIEWPORT).expect("updates");
    }
}
