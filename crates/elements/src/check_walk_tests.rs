//! The walks under a node (`nodes`, `elements`) list it first, then its
//! subtree in document order; `elements` leaves out text nodes.

use vapors_dom::NodeId;

use super::{elements, nodes};
use crate::arena::Arena;
use crate::node::{Element, Kind, Node};

fn element(arena: &mut Arena) -> NodeId {
    arena.insert(Node::new(Kind::Element(Element::new("div"))))
}

fn text(arena: &mut Arena) -> NodeId {
    arena.insert(Node::new(Kind::Text("text".to_owned())))
}

/// A root holding `a` (with a text then `a2`), a text, then `b` (with
/// `b1`); the ids in document order.
fn tree(arena: &mut Arena) -> [NodeId; 7] {
    let root = element(arena);
    let a = element(arena);
    let a_text = text(arena);
    let a2 = element(arena);
    let between = text(arena);
    let b = element(arena);
    let b1 = element(arena);
    let links = [
        (root, a),
        (a, a_text),
        (a, a2),
        (root, between),
        (root, b),
        (b, b1),
    ];
    for (parent, child) in links {
        arena.place("tree", parent, child, None);
    }
    [root, a, a_text, a2, between, b, b1]
}

#[test]
fn nodes_lists_the_root_then_its_subtree_in_document_order() {
    // Given
    let mut arena = Arena::default();
    let all = tree(&mut arena);

    // When
    let walked = nodes(&arena, all[0]);

    // Then
    assert_eq!(walked, all);
}

#[test]
fn elements_lists_the_elements_in_document_order_without_the_text_nodes() {
    // Given
    let mut arena = Arena::default();
    let [root, a, _, a2, _, b, b1] = tree(&mut arena);

    // When
    let walked = elements(&arena, root);

    // Then
    assert_eq!(walked, [root, a, a2, b, b1]);
}

#[test]
fn the_walks_of_a_text_node_are_itself_and_no_element() {
    // Given
    let mut arena = Arena::default();
    let lone = text(&mut arena);

    // When, Then
    assert_eq!(nodes(&arena, lone), [lone]);
    assert_eq!(elements(&arena, lone), Vec::<NodeId>::new());
}
