//! A row built under a detached root and then inserted once styles and lays out as the same
//! row built node by node in the live document, and the detached inserts record nothing.

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::update::Viewport;

const VIEWPORT: Viewport = Viewport {
    width: 400.0,
    height: 400.0,
    scale: 1.0,
};
// Sibling, child, descendant and structural selectors, so the marks a live insert makes matter.
const CSS: &str = "body { margin: 0; } .row { display: flex; height: 20px; } .row + .row { margin-top: 2px; } \
    .row > .cell { width: 40px; } .list .name { color: red; } .cell:first-child { width: 60px; } \
    .row.x ~ .row .cell { width: 30px; } .row:last-child { height: 30px; }";

/// A list with two rows; the list.
fn page() -> (Document, NodeId) {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_stylesheet("app.css", CSS).expect("parses");
    let list = doc.create_element("div");
    doc.set_attribute(list, "class", "list");
    let body = doc.body();
    doc.append(body, list);
    for class in ["row x", "row"] {
        let (row, _) = build(&mut doc, class);
        doc.append(list, row);
    }
    doc.update(VIEWPORT).expect("updates");
    (doc, list)
}

/// A row of two cells, one with a name and text, under a detached root; the root and its nodes.
fn build(doc: &mut Document, class: &str) -> (NodeId, Vec<NodeId>) {
    let row = doc.create_element("div");
    doc.set_attribute(row, "class", class);
    let first = doc.create_element("div");
    doc.set_attribute(first, "class", "cell");
    doc.append(row, first);
    let second = doc.create_element("div");
    doc.set_attribute(second, "class", "cell");
    doc.append(row, second);
    let name = doc.create_element("span");
    doc.set_attribute(name, "class", "name");
    doc.append(second, name);
    let text = doc.create_text("");
    doc.append(name, text);
    doc.set_text(text, "Ada");
    (row, vec![row, first, second, name])
}

/// The same row built in the live document: its root inserted first, then each node.
fn build_live(
    doc: &mut Document,
    list: NodeId,
    before: Option<NodeId>,
    class: &str,
) -> Vec<NodeId> {
    let row = doc.create_element("div");
    doc.insert_before(list, row, before);
    doc.set_attribute(row, "class", class);
    let first = doc.create_element("div");
    doc.append(row, first);
    doc.set_attribute(first, "class", "cell");
    let second = doc.create_element("div");
    doc.append(row, second);
    doc.set_attribute(second, "class", "cell");
    let name = doc.create_element("span");
    doc.append(second, name);
    doc.set_attribute(name, "class", "name");
    let text = doc.create_text("");
    doc.append(name, text);
    doc.set_text(text, "Ada");
    vec![row, first, second, name]
}

/// Every node under `list`'s rows, in tree order.
fn all_nodes(doc: &Document, list: NodeId) -> Vec<NodeId> {
    doc.children(list)
        .iter()
        .flat_map(|&row| crate::check::nodes(&doc.arena, row))
        .collect()
}

/// The border box of each of `nodes` after an update.
fn boxes(doc: &mut Document, nodes: &[NodeId]) -> Vec<Option<crate::layout::BoxRect>> {
    let painted = doc.update(VIEWPORT).expect("updates");
    nodes.iter().map(|&node| painted.border_box(node)).collect()
}

#[test]
fn a_row_built_detached_and_inserted_once_matches_one_built_in_the_live_document() {
    for at in [None, Some(0)] {
        // Given: two pages, each with two rows
        let (mut detached, list_d) = page();
        let (mut live, list_l) = page();
        let before = |doc: &Document, list| at.map(|i| doc.children(list)[i]);

        // When: a row built detached is inserted once in one, and built node by node in the other
        let (row, nodes_d) = build(&mut detached, "row");
        let before_d = before(&detached, list_d);
        detached.insert_before(list_d, row, before_d);
        let before_l = before(&live, list_l);
        let nodes_l = build_live(&mut live, list_l, before_l, "row");
        // Then: every node of every row has the same style and border box
        let (all_d, all_l) = (all_nodes(&detached, list_d), all_nodes(&live, list_l));
        assert_eq!(all_d.len(), all_l.len(), "inserted at {at:?}: node counts");
        let boxes_d = boxes(&mut detached, &all_d);
        let boxes_l = boxes(&mut live, &all_l);
        assert_eq!(boxes_d, boxes_l, "inserted at {at:?}: border boxes");
        for (d, l) in all_d.iter().zip(&all_l) {
            assert_eq!(
                detached.computed_style(*d),
                live.computed_style(*l),
                "inserted at {at:?}: style of {d:?}"
            );
        }
        assert_eq!(nodes_d.len(), nodes_l.len());
    }
}

#[test]
fn a_detached_insert_makes_no_marks_and_the_top_insert_marks_the_subtree() {
    // Given
    let (mut doc, list) = page();
    let added_before = doc.checks.added.len();

    // When: a row is built detached
    let (row, nodes) = build(&mut doc, "row");

    // Then: nothing below its root was recorded as added, until the root goes in
    assert_eq!(
        doc.checks.added.len(),
        added_before,
        "detached inserts record nothing"
    );
    doc.append(list, row);
    assert_eq!(
        doc.checks.added.last(),
        Some(&row),
        "the root's insert is recorded"
    );
    assert!(
        nodes.iter().all(|&n| doc.attached(n)),
        "its subtree is attached with it"
    );
}
