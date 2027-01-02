//! What the mixed-row tests read of a document, free of node ids: its
//! tree, each element's border box, its scene, what each point of a
//! grid hits, which element that is, and its accessibility snapshot.

use vapors_dom::NodeId;
use vapors_elements::{AxMirrorNode, Document, Viewport};

/// Points the hits are read at: every 8 px across and down, over the
/// top `HIT_HEIGHT` px, which hold every row a test mounts.
const HIT_STEP: f32 = 8.0;
const HIT_HEIGHT: f32 = 240.0;

/// Every node under body in document order: depth, tag or text, and
/// the attributes generated code writes.
pub(super) fn tree(doc: &Document) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![(doc.body(), 0usize)];
    while let Some((node, depth)) = stack.pop() {
        out.push(describe(doc, node, depth));
        let children = doc.children(node);
        stack.extend(children.into_iter().rev().map(|child| (child, depth + 1)));
    }
    out
}

fn describe(doc: &Document, node: NodeId, depth: usize) -> String {
    match doc.tag(node) {
        Some(tag) => format!(
            "{depth} <{tag} class={:?} style={:?}>",
            doc.attribute(node, "class"),
            doc.attribute(node, "style")
        ),
        None => format!("{depth} {:?}", doc.text(node)),
    }
}

/// Every element's border box in document order.
pub(super) fn boxes(doc: &Document) -> Vec<Option<[f32; 4]>> {
    let painted = doc.painted().expect("laid out");
    doc.elements()
        .into_iter()
        .map(|node| {
            painted
                .border_box(node)
                .map(|b| [b.x, b.y, b.width, b.height])
        })
        .collect()
}

/// The scene's items in paint order, each text by its string, origin
/// and glyph colours.
pub(super) fn scene(doc: &Document) -> Vec<String> {
    let painted = doc.painted().expect("laid out");
    let line = |item: &vapors_scene::Item| match item {
        vapors_scene::Item::Text { text, origin, .. } => {
            let layout = painted.text(*text);
            let colours: Vec<String> = layout.glyphs().map(|g| format!("{:?}", g.color)).collect();
            format!("Text {:?} at {origin:?} colours {colours:?}", layout.text())
        }
        other => format!("{other:?}"),
    };
    painted
        .scene()
        .items()
        .map(|(item, _)| line(&item))
        .collect()
}

/// What each point of a grid across `window` hits, by identity.
pub(super) fn hits(doc: &Document, window: Viewport) -> Vec<String> {
    let elements = doc.elements();
    let mut answers = Vec::new();
    let mut y = HIT_STEP / 2.0;
    while y < HIT_HEIGHT.min(window.height) {
        let mut x = HIT_STEP / 2.0;
        while x < window.width {
            let answer = (doc.hit([x, y])).map(|node| identity_among(doc, &elements, node));
            answers.push(format!("({x}, {y}): {answer:?}"));
            x += HIT_STEP;
        }
        y += HIT_STEP;
    }
    answers
}

/// Which element `node` is: its place among the document's elements
/// and its class, the same on a compact page and its control.
pub(super) fn identity(doc: &Document, node: NodeId) -> String {
    identity_among(doc, &doc.elements(), node)
}

/// [`identity`], `elements` the document's elements.
fn identity_among(doc: &Document, elements: &[NodeId], node: NodeId) -> String {
    let at = elements.iter().position(|&element| element == node);
    let class = doc.attribute(node, "class").unwrap_or("");
    format!("element {at:?} .{class}")
}

/// The accessibility snapshot, each node renumbered by its place among
/// the document's elements so two documents compare.
pub(super) fn ax(doc: &Document) -> Vec<AxMirrorNode> {
    let elements = doc.elements();
    let place = |id: NodeId| {
        let at = elements.iter().position(|&node| node == id);
        NodeId(at.expect("a record names an element") as u64)
    };
    let records = doc.ax_mirror_snapshot().expect("a snapshot");
    let renumber = |mut record: AxMirrorNode| {
        record.node = place(record.node);
        record.parent = record.parent.map(place);
        record
    };
    records.into_iter().map(renumber).collect()
}
