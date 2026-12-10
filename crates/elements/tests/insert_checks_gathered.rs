//! A subtree inserted node by node, as a component builds one, is
//! gathered for the style phase's checks once per node, whatever its
//! depth (`style_checks.rs`, `added_subtrees`): every insert records
//! its child as added, so each added node's own subtree is gathered
//! only when no ancestor of it was added too. A refusal anywhere in
//! such a subtree is still reported, in each order of building it.
//! Debug builds also walk the whole tree on every update and assert the
//! kept checks agree; release builds do not, so the count is the pin
//! that holds there. The refused node is an unsupported tag, not a
//! refused attribute: `set_attribute` marks its node, so an attribute
//! refusal is checked through the marks whether or not the added
//! subtrees are gathered (slice 2's slot: with nothing gathered, the
//! `tabindex` versions passed).

use crate::support;

use support::{document, refusals_at, viewport};
use vapors_dom::{Dom, NodeId};
use vapors_elements::Document;

/// A chain of `depth` elements, each in the last, built under `top`:
/// divs, the deepest a `<deepest>`.
fn chain_under(doc: &mut Document, top: NodeId, depth: usize, deepest: &str) -> Vec<NodeId> {
    let mut chain = Vec::new();
    let mut parent = top;
    for at in 1..=depth {
        let child = doc.create_element(if at == depth { deepest } else { "div" });
        doc.append(parent, child);
        chain.push(child);
        parent = child;
    }
    chain
}

/// A chain of `depth` elements built under a detached div, the deepest
/// a `<deepest>`; that div and the chain.
fn detached_chain(doc: &mut Document, depth: usize, deepest: &str) -> (NodeId, Vec<NodeId>) {
    let top = doc.create_element("div");
    let chain = chain_under(doc, top, depth, deepest);
    (top, chain)
}

/// The nodes gathered from the added subtrees by the update after a
/// chain of `depth` divs is built under a detached div and attached.
fn gathered_for_chain(depth: usize) -> usize {
    let mut doc = document();
    doc.update(viewport(100.0, 100.0)).expect("updates");
    let (top, _) = detached_chain(&mut doc, depth, "div");
    let body = doc.body();
    doc.append(body, top);
    doc.update(viewport(100.0, 100.0)).expect("updates");
    doc.update_counts().added_nodes_gathered
}

#[test]
fn a_subtree_built_node_by_node_gathers_each_node_once_at_any_depth() {
    // Given / When: chains of 4 and 16 divs under a top div
    let shallow = gathered_for_chain(4);
    let deep = gathered_for_chain(16);

    // Then: the top and each div once, not once per added ancestor
    assert_eq!((shallow, deep), (5, 17), "gathered for depths 4 and 16");
}

fn assert_refused(doc: &mut Document, says: &str) {
    let found = refusals_at(doc, viewport(100.0, 100.0));
    assert!(
        found.iter().any(|r| r.contains(says)),
        "{says} in {found:?}"
    );
}

/// The tag the tree checks refuse, created and inserted without a mark.
const REFUSED: &str = "marquee";

/// An updated document and a chain of `depth` elements built under a
/// detached div, the deepest refused by the tree checks.
fn refused_chain(depth: usize) -> (Document, NodeId, Vec<NodeId>) {
    let mut doc = document();
    doc.update(viewport(100.0, 100.0)).expect("updates");
    let (top, chain) = detached_chain(&mut doc, depth, REFUSED);
    (doc, top, chain)
}

#[test]
fn a_refusal_deep_in_a_subtree_built_before_it_is_attached_is_reported() {
    // Given
    let (mut doc, top, _) = refused_chain(6);

    // When
    let body = doc.body();
    doc.append(body, top);

    // Then
    assert_refused(&mut doc, "<marquee>");
}

#[test]
fn a_refusal_deep_in_a_subtree_built_after_it_is_attached_is_reported() {
    // Given: the top div attached first
    let mut doc = document();
    doc.update(viewport(100.0, 100.0)).expect("updates");
    let top = doc.create_element("div");
    let body = doc.body();
    doc.append(body, top);

    // When: the chain built under it, its deepest refused
    chain_under(&mut doc, top, 6, REFUSED);

    // Then
    assert_refused(&mut doc, "<marquee>");
}

#[test]
fn a_refused_node_moved_within_an_added_subtree_is_reported() {
    // Given: the chain attached, its deepest refused
    let (mut doc, top, chain) = refused_chain(6);
    let body = doc.body();
    doc.append(body, top);

    // When: the refused div moved up under the top div, in the same
    // update
    doc.append(top, chain[5]);

    // Then
    assert_refused(&mut doc, "<marquee>");
}

#[test]
fn a_refused_node_moved_out_of_an_added_subtree_into_the_tree_is_reported() {
    // Given: the chain attached, its deepest refused
    let (mut doc, top, chain) = refused_chain(6);
    let body = doc.body();
    doc.append(body, top);

    // When: the refused div moved out to the body, in the same update
    doc.append(body, chain[5]);

    // Then
    assert_refused(&mut doc, "<marquee>");
}

#[test]
fn a_refused_node_added_and_removed_before_the_update_is_not_reported() {
    // Given: the chain attached, its deepest refused
    let (mut doc, top, chain) = refused_chain(6);
    let body = doc.body();
    doc.append(body, top);

    // When: the refused div removed again before the update
    doc.remove(chain[5]);

    // Then
    let updated = doc.update(viewport(100.0, 100.0));
    assert!(updated.is_ok(), "{:?}", updated.err());
    assert_eq!(doc.update_counts().added_nodes_gathered, 6);
}
