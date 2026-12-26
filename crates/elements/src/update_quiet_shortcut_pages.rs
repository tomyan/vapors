//! The pages the shortcut's twin tests (`update_quiet_shortcut_tests.rs`)
//! update: each built twice, alike, and updated until quiet.

use vapors_dom::{Dom, NodeId, StyleKey};
use vapors_text::FontSystem;

use super::tests::{VIEWPORT, page};
use crate::document::Document;

/// `rows` rows of distinct text, updated once, then all but 20 hidden,
/// so the text cache holds text no paint shows.
pub(super) fn page_hiding_text(rows: usize) -> Document {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_stylesheet(
        "t.css",
        ".gone { display: none; } .row { font-size: 10px; }",
    )
    .expect("parses");
    let made: Vec<NodeId> = (0..rows).map(|n| row(&mut doc, n)).collect();
    doc.update(VIEWPORT).expect("updates");
    for &hidden in &made[20..] {
        doc.set_attribute(hidden, "class", "row gone");
    }
    doc.update(VIEWPORT).expect("updates");
    doc
}

/// A row whose text is unlike every other row's.
fn row(doc: &mut Document, n: usize) -> NodeId {
    let row = doc.create_element("div");
    doc.set_attribute(row, "class", "row");
    let text = doc.create_text(&format!("row {n:>40}"));
    doc.append(row, text);
    let body = doc.body();
    doc.append(body, row);
    row
}

/// A scroller of 30 rows, a list of 100 flex rows each holding a cell
/// of text (as `tests/support/lane_page.rs` frames), and an svg rect,
/// updated, then 40 of the list's rows hidden: its paint worked scroll
/// frames, framed the list's rows and holds a shape, and the text cache
/// keeps text no paint shows.
pub(super) fn page_with_frames_and_shapes() -> Document {
    let mut doc = Document::new(FontSystem::bundle_only());
    let css = "body { margin: 0; } .scroll { overflow: auto; height: 100px; } \
               .row { height: 10px; } .icon { display: block; } \
               .item { display: flex; height: 20px; } .cell { width: 40px; } \
               .gone { display: none; }";
    doc.add_stylesheet("t.css", css).expect("parses");
    let body = doc.body();
    let scroll = child(&mut doc, body, "div", "scroll");
    let list = child(&mut doc, scroll, "div", "list");
    for _ in 0..30 {
        child(&mut doc, list, "div", "row");
    }
    let items = child(&mut doc, body, "div", "items");
    let mut made = Vec::new();
    for n in 0..100 {
        let item = child(&mut doc, items, "div", "item");
        made.push(item);
        let cell = child(&mut doc, item, "div", "cell");
        let text = doc.create_text(&format!("item {n}"));
        doc.append(cell, text);
    }
    let svg = child(&mut doc, body, "svg", "icon");
    for (name, value) in [
        ("viewBox", "0 0 16 16"),
        ("width", "16"),
        ("height", "16"),
        ("aria-hidden", "true"),
    ] {
        doc.set_attribute(svg, name, value);
    }
    let rect = child(&mut doc, svg, "rect", "");
    for (name, value) in [
        ("width", "12"),
        ("height", "8"),
        ("rx", "3"),
        ("fill", "red"),
    ] {
        doc.set_attribute(rect, name, value);
    }
    doc.update(VIEWPORT).expect("updates");
    for &item in &made[60..] {
        doc.set_attribute(item, "class", "item gone");
    }
    doc.update(VIEWPORT).expect("updates");
    doc
}

/// A new `tag` appended to `parent`, of `class` unless it is empty.
fn child(doc: &mut Document, parent: NodeId, tag: &str, class: &str) -> NodeId {
    let node = doc.create_element(tag);
    if !class.is_empty() {
        doc.set_attribute(node, "class", class);
    }
    doc.append(parent, node);
    node
}

/// A keyed row's template key: the only element of its key, so the
/// share table's entry for it is held by it alone.
static LONE: StyleKey = StyleKey {
    site: "crates/elements/src/update_quiet_shortcut_pages.rs:1",
    scope: Some("vapors-elements/quiet.wisp"),
    tag: "div",
    classes: &["lone"],
    toggles: &[],
    attributes: &[],
    style: None,
    bound: &[],
    winners: vapors_dom::Winners::Unanalysed,
};

/// `page()` with a keyed row of its own shared style added, then
/// removed while freed nodes are held, then reclaimed: the shared style
/// the row held is released, for the next restyle's sweep.
pub(super) fn page_after_a_reclaim() -> Document {
    let (mut doc, row) = page();
    doc.hold_freed(true);
    doc.add_style(vapors_dom::CompiledSheet::for_tests(
        "vapors-elements/quiet.wisp",
        ".lone { color: rgb(1 2 3); }",
    ));
    let lone = doc.create_keyed_element(&LONE);
    doc.append(row, lone);
    doc.update(VIEWPORT).expect("updates");
    doc.remove(lone);
    doc.update(VIEWPORT).expect("updates");
    let _ = doc.reclaim(usize::MAX);
    doc
}
