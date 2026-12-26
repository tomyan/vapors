//! What a list is: a block container of at least [`MIN_ROWS`] element
//! children with an x clip above its rows, under no row of another list.

use taffy::{Display, Overflow, Position};
use vapors_dom::NodeId;

use crate::arena::Arena;
use crate::node::Kind;
use crate::style::UsedMap;

/// The fewest element children that make a block container a list.
/// Below it the proof is not worth its cost; 16 is E706's diagnostic
/// value, not yet measured against other sizes.
pub(super) const MIN_ROWS: usize = 16;

/// Whether `parent` is a block container of at least `MIN_ROWS` element
/// children with an x clip above its rows, under no row of another.
pub(super) fn is_list(arena: &Arena, used: &UsedMap, parent: NodeId) -> bool {
    listed(arena, used, parent) && !under_a_row(arena, used, parent)
}

/// [`is_list`] but for what stands above `parent`.
fn listed(arena: &Arena, used: &UsedMap, parent: NodeId) -> bool {
    let block = used
        .get(&parent)
        .is_some_and(|used| used.layout.display == Display::Block);
    block && long_enough(arena, parent) && x_clipped(arena, used, parent)
}

/// Whether `node` or a node above it is a child of what [`listed`]
/// answers and may itself be a row. A list under another's row defers
/// nothing: its rows would be asked only once that row is built, a pass
/// later for each such level. A child with a child in flow is never a
/// deferred row, and a list under it defers.
fn under_a_row(arena: &Arena, used: &UsedMap, node: NodeId) -> bool {
    let parent_of = |node: NodeId| arena.get(node, "row_defer").parent;
    let mut child = node;
    while let Some(parent) = parent_of(child) {
        if listed(arena, used, parent) && only_absolute_children(arena, used, child) {
            return true;
        }
        child = parent;
    }
    false
}

/// Whether `parent` has at least `MIN_ROWS` element children.
pub(super) fn long_enough(arena: &Arena, parent: NodeId) -> bool {
    let element = |child: &NodeId| arena.get(*child, "row_defer").element().is_some();
    arena
        .each_child(parent)
        .filter(element)
        .take(MIN_ROWS)
        .count()
        == MIN_ROWS
}

/// Whether `from` or a box above it clips x before one scrolls x.
fn x_clipped(arena: &Arena, used: &UsedMap, from: NodeId) -> bool {
    let mut above = Some(from);
    while let Some(node) = above {
        let Some(style) = used.get(&node) else {
            return false;
        };
        match style.layout.overflow.x {
            Overflow::Visible => above = arena.get(node, "row_defer").parent,
            Overflow::Clip | Overflow::Hidden => return true,
            Overflow::Scroll => return false,
        }
    }
    false
}

/// Whether `node` is in flow and each of its children that makes a box
/// is an absolutely positioned element: no text, no in-flow child.
pub(super) fn only_absolute_children(arena: &Arena, used: &UsedMap, node: NodeId) -> bool {
    let placed = |node: NodeId| {
        used.get(&node).map(|used| {
            let style = &used.layout;
            (style.display, style.position)
        })
    };
    let Some((_, Position::Static | Position::Relative)) = placed(node) else {
        return false;
    };
    arena
        .each_child(node)
        .all(|child| match &arena.get(child, "row_defer").kind {
            Kind::Text(text) => text.trim().is_empty(),
            Kind::Element(_) => matches!(
                placed(child),
                Some((Display::None, _) | (_, Position::Absolute))
            ),
        })
}
