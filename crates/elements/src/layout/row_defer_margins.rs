//! The order guard: a list's children go down the page in order unless
//! a block margin may be negative. The search for the rows on screen
//! (`row_defer_seek.rs`) halves a list's rows by their place and needs
//! that order; a container that may lack it is no list.

use taffy::{Display, Overflow, Position};
use vapors_dom::NodeId;

use super::Rows;
use crate::arena::Arena;
use crate::style::UsedMap;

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
