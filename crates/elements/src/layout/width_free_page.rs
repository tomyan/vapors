//! The pages the width-free tests lay out, and what "as fresh" means
//! for them: every item drawn with its clip and every element's border
//! box and padding origin equal to a page built and laid out once at
//! the final width with width-free answers switched off.

use vapors_dom::NodeId;
use vapors_scene::{Item, TextId};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::update::Viewport;

/// Where a failure points, and how to rerun it.
pub(super) const FIX: &str = "a box's answer reused across a parent-width change (layout/width_free.rs); \
    reproduce: cargo nextest run -p vapors-elements layout::width_free";

/// A viewport `width` CSS px wide.
pub(super) fn at(width: f32) -> Viewport {
    Viewport {
        width,
        height: 200.0,
        scale: 1.0,
    }
}

/// A page styled by `css`, built by `build`, laid out at `width`, its
/// lanes as in production.
pub(super) fn page(css: &str, width: f32, build: &dyn Fn(&mut Document, NodeId)) -> Document {
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    build(&mut doc, body);
    doc.add_stylesheet("page.css", css).expect("parses");
    doc.update(at(width)).expect("updates");
    doc
}

/// `div.class` under `parent`, with `text` in it when given.
pub(super) fn div(doc: &mut Document, parent: NodeId, class: &str, text: Option<&str>) -> NodeId {
    super::lane_page::element(doc, parent, class, text)
}

/// Whether the last update laid the box of `node` out rather than
/// answering from its cache.
pub(super) fn laid_out(doc: &Document, node: NodeId) -> bool {
    let slot = doc.boxes.slot_of(node).expect("a box");
    doc.boxes.last_laid_out.contains(&slot)
}

/// Whether the box of `node` holds width-free answers.
pub(super) fn holds_width_free(doc: &Document, node: NodeId) -> bool {
    let layout_box = doc.boxes.element(node).expect("a box");
    layout_box.width_free_answers.is_some()
}

/// Panics naming the first way `doc` differs from the same page built
/// and laid out once at `width` without width-free answers
/// (`width_free::without`), so a wrong answer the rule gives every time
/// fails as well as a stale one.
pub(super) fn assert_as_fresh(
    doc: &Document,
    css: &str,
    width: f32,
    build: &dyn Fn(&mut Document, NodeId),
    what: &str,
) {
    let fresh = super::width_free::without(|| page(css, width, build));
    assert_eq!(
        positions(doc),
        positions(&fresh),
        "positions, {what}; {FIX}"
    );
    assert_eq!(drawn(doc), drawn(&fresh), "items drawn, {what}; {FIX}");
}

fn drawn(doc: &Document) -> Vec<String> {
    let painted = doc.painted().expect("painted");
    let items = painted.scene().items().map(|(mut item, clip)| {
        let mut string = String::new();
        if let Item::Text { text, .. } = &mut item {
            painted.text(*text).text().clone_into(&mut string);
            *text = TextId(0);
        }
        format!("{item:?} {string:?} {clip:?}")
    });
    items.collect()
}

fn positions(doc: &Document) -> Vec<String> {
    let painted = doc.painted().expect("painted");
    let mut out = Vec::new();
    let mut stack = vec![doc.body()];
    while let Some(node) = stack.pop() {
        out.push(format!(
            "{:?} {:?}",
            painted.border_box(node),
            painted.padding_origin(node)
        ));
        stack.extend(doc.children(node).into_iter().rev());
    }
    out
}
