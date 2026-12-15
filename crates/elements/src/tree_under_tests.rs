//! `Arena::each_under`: the nodes of a subtree, its root first, in
//! document order, walked along the links with no list.

use vapors_dom::NodeId;

use crate::arena::Arena;
use crate::node::{Element, Kind, Node};

fn element(arena: &mut Arena, parent: Option<NodeId>) -> NodeId {
    let node = arena.insert(Node::new(Kind::Element(Element::new("div"))));
    if let Some(parent) = parent {
        arena.place("test", parent, node, None);
    }
    node
}

fn text(arena: &mut Arena, parent: NodeId) -> NodeId {
    let node = arena.insert(Node::new(Kind::Text("text".into())));
    arena.place("test", parent, node, None);
    node
}

/// The walk `check::nodes` made before `each_under`: a stack of nodes
/// to visit, each node's children pushed last first.
fn walked_with_a_stack(arena: &Arena, root: NodeId) -> Vec<NodeId> {
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        out.push(node);
        stack.extend(arena.each_child_reversed(node));
    }
    out
}

/// top > [before, root > [a > [a1, text], empty, b > [b1 > [b2]]], after]
fn tree() -> (Arena, NodeId, Vec<NodeId>) {
    let mut arena = Arena::default();
    let top = element(&mut arena, None);
    let _before = element(&mut arena, Some(top));
    let root = element(&mut arena, Some(top));
    let a = element(&mut arena, Some(root));
    let a1 = element(&mut arena, Some(a));
    let a_text = text(&mut arena, a);
    let empty = element(&mut arena, Some(root));
    let b = element(&mut arena, Some(root));
    let b1 = element(&mut arena, Some(b));
    let b2 = element(&mut arena, Some(b1));
    let _after = element(&mut arena, Some(top));
    (arena, root, vec![root, a, a1, a_text, empty, b, b1, b2])
}

#[test]
fn a_subtree_is_walked_root_first_in_document_order_and_no_further() {
    // Given: a subtree whose last child's last descendant is three deep,
    // with a sibling before its root and one after
    let (arena, root, expected) = tree();

    // When
    let walked: Vec<NodeId> = arena.each_under(root).collect();

    // Then: its nodes in order, ending inside it, as the stack walk gave
    assert_eq!(walked, expected);
    assert_eq!(walked, walked_with_a_stack(&arena, root));
}

#[test]
fn every_subtree_of_a_tree_is_walked_as_the_stack_walk_walked_it() {
    // Given, When, Then: from each node of the tree, the top included
    let (arena, root, nodes) = tree();
    let top = arena.get(root, "test").parent.expect("a top");
    for &from in nodes.iter().chain([&top]) {
        let walked: Vec<NodeId> = arena.each_under(from).collect();
        assert_eq!(walked, walked_with_a_stack(&arena, from), "from {from:?}");
    }
}

#[test]
fn a_node_with_no_children_is_walked_alone_whether_placed_or_not() {
    // Given: a detached element, and a leaf that has a next sibling
    let mut arena = Arena::default();
    let detached = element(&mut arena, None);
    let parent = element(&mut arena, None);
    let leaf = element(&mut arena, Some(parent));
    let _next = element(&mut arena, Some(parent));

    // Then
    assert_eq!(arena.each_under(detached).collect::<Vec<_>>(), [detached]);
    assert_eq!(arena.each_under(leaf).collect::<Vec<_>>(), [leaf]);
}
