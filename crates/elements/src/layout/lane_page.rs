//! The pages the lane tests lay out: a stylesheet and divs
//! under body, updated once.

use vapors_dom::{Dom, NodeId as DomNode};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::update::Viewport;

pub(crate) const VIEWPORT: Viewport = Viewport {
    width: 300.0,
    height: 200.0,
    scale: 1.0,
};

/// A page styled by `css`, built under body by `build`, laid out once.
pub(crate) fn page(css: &str, build: impl FnOnce(&mut Document, DomNode)) -> Document {
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    build(&mut doc, body);
    doc.add_stylesheet("page.css", css).expect("parses");
    doc.boxes.lanes_off = true;
    doc.update(VIEWPORT).expect("updates");
    doc
}

/// `div.class` under `parent`, with `text` in it when given.
pub(crate) fn element(
    doc: &mut Document,
    parent: DomNode,
    class: &str,
    text: Option<&str>,
) -> DomNode {
    let node = doc.create_element("div");
    doc.set_attribute(node, "class", class);
    doc.append(parent, node);
    if let Some(text) = text {
        let text = doc.create_text(text);
        doc.append(node, text);
    }
    node
}

/// `ask` run on the box tree of `doc`, laid out, its block containers
/// laid out by lanes where `lanes_enabled`.
pub(crate) fn on_box_tree<T>(
    doc: &mut Document,
    lanes_enabled: bool,
    ask: impl FnOnce(&mut super::tree::BoxTree<'_>) -> T,
) -> T {
    let kept = doc.kept.as_ref().expect("updated");
    let placed = std::mem::take(&mut doc.boxes.placed);
    let mut lanes = placed.lanes.borrow_mut();
    ask(&mut super::tree::BoxTree {
        boxes: placed.boxes,
        fonts: &mut doc.fonts,
        cache: &mut doc.texts,
        scale: VIEWPORT.scale,
        calcs: &kept.calcs,
        written: super::Written::default(),
        calls: 0,
        disowned: 0,
        lanes: &mut lanes,
        lanes_enabled,
        stale: rustc_hash::FxHashSet::default(),
        lane_counts: super::LaneCounts::default(),
        asides: super::lane_aside::Asides::default(),
        under_many: 0,
        alike: super::alike::Alike::default(),
        shells: super::block_shell::Shells::default(),
        regions: None,
        row_programs: false,
    })
}
