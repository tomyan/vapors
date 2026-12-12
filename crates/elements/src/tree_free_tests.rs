//! `free_subtree` frees each node after its children, and the children in
//! order. The free list is taken from its end, so that order decides which
//! slot each later node gets: the ids of everything created after a
//! removal follow it.

use vapors_dom::NodeId;

use crate::arena::{Arena, index_of};
use crate::node::{Element, Kind, Node};

fn element(arena: &mut Arena) -> NodeId {
    arena.insert(Node::new(Kind::Element(Element::new("div"))))
}

/// A root holding `a` (with `a1` and `a2`) then `b` (with `b1`); the ids
/// in that order: root, a, a1, a2, b, b1.
fn tree(arena: &mut Arena) -> [NodeId; 6] {
    let ids = [(); 6].map(|()| element(arena));
    let [root, a, a1, a2, b, b1] = ids;
    for (parent, child) in [(root, a), (a, a1), (a, a2), (root, b), (b, b1)] {
        arena.place("tree", parent, child, None);
    }
    ids
}

#[test]
fn a_freed_subtree_s_slots_are_taken_again_parents_before_children_last_child_first() {
    // Given
    let mut arena = Arena::default();
    let [root, a, a1, a2, b, b1] = tree(&mut arena);

    // When
    arena.free_subtree(root);

    // Then: freed a1, a2, a, b1, b, root, so taken again from the end
    for old in [root, a, a1, a2, b, b1] {
        assert!(!arena.contains(old), "{old:?} is still in the arena");
    }
    let taken: Vec<u32> = (0..6).map(|_| index_of(element(&mut arena))).collect();
    let expected = [root, b, b1, a, a2, a1].map(index_of);
    assert_eq!(
        taken, expected,
        "the slots of a freed subtree are taken again in another order: free_subtree frees each node after its children, the children in order (tree.rs)"
    );
}

#[test]
fn freeing_a_subtree_leaves_its_siblings_and_their_children() {
    // Given
    let mut arena = Arena::default();
    let [root, a, a1, a2, b, b1] = tree(&mut arena);
    arena.detach(a);

    // When
    arena.free_subtree(a);

    // Then
    for gone in [a, a1, a2] {
        assert!(!arena.contains(gone), "{gone:?} is still in the arena");
    }
    assert_eq!(arena.children(root), [b]);
    assert_eq!(arena.children(b), [b1]);
}
