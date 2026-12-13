//! `box_children`: the children the box build walks, in order, and none
//! for an `svg`, whose children are drawn as its content.

use vapors_dom::NodeId;

use super::box_children;
use crate::arena::Arena;
use crate::node::{Element, Kind, Node};

fn element(arena: &mut Arena, tag: &str) -> NodeId {
    arena.insert(Node::new(Kind::Element(Element::new(tag))))
}

/// A `tag` element holding `count` new children; it and them.
fn holding(arena: &mut Arena, tag: &str, count: usize) -> (NodeId, Vec<NodeId>) {
    let parent = element(arena, tag);
    let children: Vec<NodeId> = (0..count).map(|_| element(arena, "span")).collect();
    for &child in &children {
        arena.place("test", parent, child, None);
    }
    (parent, children)
}

#[test]
fn an_element_s_children_are_walked_in_order_whether_none_one_or_several() {
    for count in [0, 1, 4] {
        // Given
        let mut arena = Arena::default();
        let (parent, children) = holding(&mut arena, "div", count);

        // When
        let walked: Vec<NodeId> = box_children(&arena, parent).collect();

        // Then
        assert_eq!(walked, children, "{count} children");
        assert_eq!(walked, arena.children(parent), "{count} children");
    }
}

#[test]
fn a_child_placed_before_another_is_walked_before_it() {
    // Given: two children, then a third placed before the second
    let mut arena = Arena::default();
    let (parent, children) = holding(&mut arena, "div", 2);
    let between = element(&mut arena, "span");
    arena.place("test", parent, between, Some(children[1]));

    // When
    let walked: Vec<NodeId> = box_children(&arena, parent).collect();

    // Then
    assert_eq!(walked, [children[0], between, children[1]]);
}

#[test]
fn an_svg_s_children_are_not_walked() {
    // Given
    let mut arena = Arena::default();
    let (svg, children) = holding(&mut arena, "svg", 2);
    assert_eq!(arena.children(svg), children);

    // When
    let walked: Vec<NodeId> = box_children(&arena, svg).collect();

    // Then
    assert_eq!(walked, Vec::<NodeId>::new());
}
