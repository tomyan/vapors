//! Node-free instances in the rows of a long list: the off-screen row
//! deferral (`layout/row_defer.rs`) bounds a node-free instance from its
//! template, as it bounds a row of nodes from its arena children.

use vapors_dom::{CompiledSheet, Dom, NodeId};
use vapors_text::FontSystem;

use super::test_page::{BASE, SCOPE, TEMPLATE, record, viewport};
use crate::document::Document;

const CSS: &str = ".list { height: 100px; overflow: hidden auto; } \
    .outer { position: relative; height: 20px; } \
    .holder { position: absolute; top: 0; left: 0; width: 50px; }";

fn div(doc: &mut Document, parent: NodeId, class: &str) -> NodeId {
    let node = doc.create_element("div");
    doc.set_attribute(node, "class", class);
    doc.append(parent, node);
    node
}

/// A document of 200 rows of 20px in a scroller 100px tall, updated
/// once: each row an instance, or with `nested` a plain row holding one
/// in an absolute box; the instances node-free or node by node.
fn list(node_free: bool, nested: bool) -> Document {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.compact_for_tests(node_free);
    doc.add_style(CompiledSheet::for_tests(SCOPE, BASE));
    doc.add_stylesheet("list.css", CSS).expect("parses");
    let body = doc.body();
    let scroller = div(&mut doc, body, "list");
    for _ in 0..200 {
        let mut parent = scroller;
        if nested {
            let outer = div(&mut doc, scroller, "outer");
            parent = div(&mut doc, outer, "holder");
        }
        let root = doc.mount_instance(&TEMPLATE, record(&[false]));
        doc.append(parent, root);
    }
    doc.update(viewport()).expect("updates");
    doc
}

#[test]
fn a_node_free_row_is_deferred_where_the_same_row_of_nodes_is() {
    // Given, When
    let free = list(true, false);
    let nodes = list(false, false);

    // Then: the rows off screen defer on both pages, and the node-free
    // rows stay node-free (bounded from their template)
    assert!(nodes.deferred_rows() > 100, "the control's rows defer");
    assert_eq!(
        free.deferred_rows(),
        nodes.deferred_rows(),
        "the same rows defer"
    );
    assert_eq!(
        free.compact_root_ids().len(),
        200,
        "and each stays node-free"
    );
}

#[test]
fn a_row_holding_a_node_free_instance_is_deferred_as_the_row_of_nodes_is() {
    // Given, When: plain rows, each with an instance in an absolute box
    let free = list(true, true);
    let nodes = list(false, true);

    // Then
    assert!(nodes.deferred_rows() > 100, "the control's rows defer");
    assert_eq!(
        free.deferred_rows(),
        nodes.deferred_rows(),
        "the same rows defer"
    );
    assert_eq!(
        free.compact_root_ids().len(),
        200,
        "and each stays node-free"
    );
}
