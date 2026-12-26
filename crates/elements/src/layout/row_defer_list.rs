//! What a list is: a block container of at least [`MIN_ROWS`] element
//! children with an x clip above its rows, under no row of another list.

use taffy::{Display, Overflow, Position};
use vapors_dom::NodeId;

use super::Rows;
use crate::arena::Arena;
use crate::node::Kind;
use crate::style::UsedMap;

/// The fewest element children that make a block container a list.
/// Below it the proof is not worth its cost; 16 is E706's diagnostic
/// value, not yet measured against other sizes.
pub(super) const MIN_ROWS: usize = 16;

/// Whether `parent` is a block container of at least `MIN_ROWS` element
/// children with an x clip above its rows, under no row of another.
fn is_list(arena: &Arena, used: &UsedMap, parent: NodeId) -> bool {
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

/// `from` and each box above it that clips y.
fn y_clips(arena: &Arena, used: &UsedMap, from: NodeId) -> Vec<NodeId> {
    let above = std::iter::successors(Some(from), |node| arena.get(*node, "row_defer").parent);
    let clips = |node: &NodeId| {
        used.get(node)
            .is_some_and(|used| used.layout.overflow.y != Overflow::Visible)
    };
    above.filter(clips).collect()
}

/// Whether a block margin of `style` is negative.
fn negative_margin(style: &taffy::Style) -> bool {
    let negative =
        |margin: taffy::LengthPercentageAuto| !margin.is_auto() && margin.into_raw().value() < 0.0;
    negative(style.margin.top) || negative(style.margin.bottom)
}

/// Whether `style`'s box takes part in its parent's flow.
fn in_flow(style: &taffy::Style) -> bool {
    style.display != Display::None && style.position != Position::Absolute
}

/// Whether a child's margin can leave `style`'s box and move the box
/// itself: a block that clips nothing. Borders and padding, which also
/// stop it, are not read: more containers are then held unordered.
fn passes_margins(style: &taffy::Style) -> bool {
    let visible = style.overflow.x == Overflow::Visible && style.overflow.y == Overflow::Visible;
    style.display == Display::Block && visible
}

impl Rows {
    /// Whether `parent` is a list this pass, asked once a pass: a list
    /// shape (`is_list`) under a y clip, whose children go down the page
    /// in order. Rows are sought within the clip
    /// (`row_defer_window.rs`); with none, every row could be hit at
    /// some point, and all are built.
    pub(super) fn listed_now(&mut self, arena: &Arena, used: &UsedMap, parent: NodeId) -> bool {
        if let Some(&list) = self.is_list.get(&parent) {
            return list;
        }
        let clips = y_clips(arena, used, parent);
        let ordered = !self.unordered.contains_key(&parent);
        let list = ordered && !clips.is_empty() && is_list(arena, used, parent);
        if list {
            self.clips.insert(parent, clips);
        }
        self.is_list.insert(parent, list);
        list
    }

    /// Notes `node`, asked about by the build: an element in flow with a
    /// negative block margin may sit above the sibling before it, and
    /// so may the boxes around it that pass its margin on. Each such
    /// container is no list while the element says so; the search for
    /// the rows on screen (`row_defer_seek.rs`) needs rows in order.
    pub(super) fn note_margins(&mut self, arena: &Arena, used: &UsedMap, node: NodeId) {
        let style = |node: NodeId| used.get(&node).map(|used| &*used.layout);
        if !style(node).is_some_and(negative_margin) {
            if !self.unordered.is_empty() {
                self.unordered
                    .retain(|_, by| !(by.remove(&node) && by.is_empty()));
            }
            return;
        }
        let mut child = node;
        while style(child).is_some_and(in_flow) {
            let Some(parent) = arena.get(child, "row_defer").parent else {
                return;
            };
            self.unordered.entry(parent).or_default().insert(node);
            self.is_list.insert(parent, false);
            if !style(parent).is_some_and(passes_margins) {
                return;
            }
            child = parent;
        }
    }
}
