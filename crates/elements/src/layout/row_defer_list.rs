//! What a list is: a block container of at least [`MIN_ROWS`] element
//! children with an x clip above its rows, under no row of another
//! list, and the boxes that clip its y, which bound where its rows are
//! sought (`row_defer_window.rs`). The order its children must keep is
//! in `row_defer_margins.rs`.

use taffy::{Display, Overflow, Position};
use vapors_dom::NodeId;
use vapors_dom::instance::TemplateKind;

use super::Rows;
use crate::arena::Arena;
use crate::dom_keyed::instance::Instance;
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
    // a node-free root's children are its template's (`instance.rs`)
    if let Some(instance) = arena.get(node, "row_defer").node_free_instance() {
        return members_absolute(instance);
    }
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

/// [`only_absolute_children`] of a node-free instance's root, read from
/// its template: each text blank, each element absolute or not shown.
fn members_absolute(instance: &Instance) -> bool {
    instance.child_indices(0).all(
        |index| match &instance.template.nodes[usize::from(index)].kind {
            TemplateKind::Literal(text) => text.trim().is_empty(),
            TemplateKind::Hole(slot) => instance.record.text(*slot).trim().is_empty(),
            TemplateKind::Element(_) => {
                instance
                    .styles
                    .used(usize::from(index))
                    .is_some_and(|used| {
                        used.layout.display == Display::None
                            || used.layout.position == Position::Absolute
                    })
            }
        },
    )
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
}
