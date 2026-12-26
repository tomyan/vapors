//! A node-free row's descendants answer every query as their nodes do
//! (E712 R2, E716 review T1, T2, T9): each id paired by its place in
//! `elements()` with a control mounted node by node, after mounting and
//! each search step.
use crate::app::{Mounted, mount_with};
use crate::headless::refresh_at;
use std::collections::HashMap;
use vapors_dom::{Dom, NodeId};
use vapors_elements::Document;

const ROWS: usize = 6;
const FIX: &str = "see crates/elements/src/instance_queries.rs; reproduce: cargo nextest run -p vapors-gui-bench-app --features e712-node-free instance_rows_queries";

/// What one node shows a query: tag or text, class, style, key.
fn shown(doc: &Document, node: NodeId) -> String {
    let key = doc.style_key(node).map(|key| key.site);
    format!(
        "{:?} {:?} class {:?} style {:?} key {key:?} current {:?}",
        doc.tag(node),
        doc.text(node),
        doc.attribute(node, "class"),
        doc.attribute(node, "style"),
        doc.current_attribute(node, "class")
            .or(doc.current_text(node)),
    )
}

/// Each element and what it and its children show, its parent by place.
fn described(doc: &Document) -> Vec<String> {
    let elements = doc.elements();
    let place: HashMap<NodeId, usize> = elements
        .iter()
        .enumerate()
        .map(|(at, &id)| (id, at))
        .collect();
    let line = |node: NodeId| {
        let children: Vec<String> = doc
            .children(node)
            .iter()
            .map(|&child| shown(doc, child))
            .collect();
        let parent = doc.parent(node).map(|parent| place[&parent]);
        format!(
            "{} parent {parent:?} children {children:?}",
            shown(doc, node)
        )
    };
    elements.iter().map(|&node| line(node)).collect()
}

/// Each element's computed style as `Debug` shows it.
fn computed(doc: &Document) -> Vec<String> {
    let styles = doc
        .elements()
        .into_iter()
        .map(|node| format!("{:?}", doc.computed_style(node)));
    styles.collect()
}

fn both(width: f32) -> (Mounted, Mounted) {
    let (node_free, control) = (crate::app::mount_node_free(ROWS), mount_with(ROWS, false));
    refresh_at(&node_free, width);
    refresh_at(&control, width);
    (node_free, control)
}

fn step(mounted: [&Mounted; 2], text: &str, width: f32) {
    for one in mounted {
        one.search.set(text.into());
        refresh_at(one, width);
    }
}

#[test]
fn a_node_free_rows_descendants_answer_the_tree_queries_their_nodes_answer() {
    // Given
    let (node_free, control) = both(1280.0);

    for (name, text) in [
        ("mounted", None),
        ("type n", Some("n")),
        ("clear", Some("")),
    ] {
        // When
        if let Some(text) = text {
            step([&node_free, &control], text, 1280.0);
        }

        // Then
        let (ours, theirs) = (node_free.document.borrow(), control.document.borrow());
        assert!(
            ours.node_free_roots() > 0,
            "{name}: no node-free row\n{FIX}"
        );
        assert_eq!(described(&ours), described(&theirs), "{name}\n{FIX}");
        assert_eq!(
            ours.inner_html(ours.body()),
            theirs.inner_html(theirs.body()),
            "{name}\n{FIX}"
        );
    }
}

#[test]
fn a_node_free_rows_descendants_answer_the_computed_styles_their_nodes_hold() {
    for width in [1280.0, 900.0, 600.0] {
        // Given
        let (node_free, control) = both(width);

        for (name, text) in [
            ("mounted", None),
            ("type n", Some("n")),
            ("clear", Some("")),
        ] {
            // When
            if let Some(text) = text {
                step([&node_free, &control], text, width);
            }

            // Then
            let (ours, theirs) = (node_free.document.borrow(), control.document.borrow());
            assert_eq!(
                computed(&ours),
                computed(&theirs),
                "{name} at {width}\n{FIX}"
            );
        }
    }
}

#[test]
fn a_kept_node_free_rows_descendant_ids_stay_the_same_through_a_search_step() {
    // Given: each row's reserved ids
    let (node_free, _) = both(1280.0);
    let before: HashMap<NodeId, Vec<NodeId>> = {
        let doc = node_free.document.borrow();
        doc.node_free_root_ids()
            .into_iter()
            .map(|root| (root, doc.reserved_ids(root)))
            .collect()
    };

    // When: a step that keeps some rows
    node_free.search.set("n".into());
    refresh_at(&node_free, 1280.0);

    // Then: each kept row holds the same ids, each still held
    let doc = node_free.document.borrow();
    let kept = doc.node_free_root_ids();
    assert!(
        !kept.is_empty() && kept.len() < ROWS,
        "the step kept {} of {ROWS}\n{FIX}",
        kept.len()
    );
    for root in kept {
        let ids = doc.reserved_ids(root);
        assert_eq!(ids, before[&root], "{FIX}");
        assert!(ids.iter().all(|&id| doc.contains(id)), "{FIX}");
    }
}
