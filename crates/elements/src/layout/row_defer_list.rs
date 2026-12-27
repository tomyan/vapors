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

/// Whether `from` or a box above it clips x before one scrolls x. The
/// boxes above an out-of-flow box are not asked: it is clipped by its
/// containing block's chain (`clip_tree.rs`), which is not read here.
fn x_clipped(arena: &Arena, used: &UsedMap, from: NodeId) -> bool {
    let mut above = Some(from);
    while let Some(node) = above {
        let Some(style) = used.get(&node).map(|used| &*used.layout) else {
            return false;
        };
        match style.overflow.x {
            Overflow::Clip | Overflow::Hidden => return true,
            Overflow::Scroll => return false,
            Overflow::Visible if out_of_flow(style) => return false,
            Overflow::Visible => above = arena.get(node, "row_defer").parent,
        }
    }
    false
}

/// Whether `style`'s box is placed by its containing block and not by
/// its parent's flow.
fn out_of_flow(style: &taffy::Style) -> bool {
    !matches!(style.position, Position::Static | Position::Relative)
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

/// `from` and the boxes above it that clip its y, as far as an
/// out-of-flow box: what is above that clips it only through its
/// containing block (`clip_tree.rs`), which is not read here. The root
/// and the body are not counted: their `overflow` may be the
/// viewport's (`clip.rs` `clipping`); nor is a list as tall as its
/// rows ([`as_tall_as_rows`]), whose box holds every one. Fewer clips make a larger window, and a
/// list with none is no list: its rows would be built alone and then,
/// all being in the window, in full.
fn y_clips(arena: &Arena, used: &UsedMap, from: NodeId) -> Vec<NodeId> {
    let parent_of = |node: NodeId| arena.get(node, "row_defer").parent;
    let mut clips = Vec::new();
    let mut above = Some(from);
    while let Some(node) = above {
        let Some(style) = used.get(&node).map(|used| &*used.layout) else {
            return Vec::new();
        };
        above = parent_of(node);
        let root_or_body = above.is_none_or(|parent| parent_of(parent).is_none());
        // the list's own box bounds none of its rows while as tall as they
        let holder = || above.and_then(|parent| used.get(&parent));
        let grows = node == from && as_tall_as_rows(style, holder().map(|used| &*used.layout));
        if style.overflow.y != Overflow::Visible && !root_or_body && !grows {
            clips.push(node);
        }
        if out_of_flow(style) {
            break;
        }
    }
    clips
}

/// Whether a list of `style` in `parent` is taken to be as tall as its
/// rows: no height and no greatest height of its own, and in a block's
/// flow, or out of flow with an edge left to its content. A flex or a
/// grid item, or a box held at its top and its bottom, may be sized by
/// what holds it. A wrong answer costs time only: a clip counted for a
/// list that grows has every row built twice, one left out for a list
/// that does not may leave it no list.
fn as_tall_as_rows(style: &taffy::Style, parent: Option<&taffy::Style>) -> bool {
    let free = if out_of_flow(style) {
        style.inset.top.is_auto() || style.inset.bottom.is_auto()
    } else {
        parent.is_some_and(|parent| parent.display == taffy::Display::Block)
    };
    style.size.height.is_auto() && style.max_size.height.is_auto() && free
}

/// Whether a block margin of `style` may be negative: any that is
/// neither `auto` nor a length in pixels of 0 or more. A percentage or
/// a `calc()` is not resolved here.
fn negative_margin(style: &taffy::Style) -> bool {
    let negative = |margin: taffy::LengthPercentageAuto| {
        let raw = margin.into_raw();
        let pixels = (raw.tag() == taffy::CompactLength::LENGTH_TAG).then(|| raw.value());
        !margin.is_auto() && !pixels.is_some_and(|pixels| pixels >= 0.0)
    };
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
