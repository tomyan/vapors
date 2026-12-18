//! What a placed absolute box's own overflow style gives it: its scroll
//! bars, and what it adds to its containing block's scrollable
//! overflow, as Taffy works them out (`tree_oof.rs`).

use taffy::{Layout, Overflow, Point, Rect, Size, Style};

/// A placed box's overflow, scroll-bar width, and whether its
/// containment contains its overflow.
#[derive(Clone, Copy)]
pub(super) struct Own {
    overflow: Point<Overflow>,
    scrollbar_width: f32,
    contained: bool,
}

impl Own {
    pub(super) fn of(style: &Style) -> Self {
        Self {
            overflow: style.overflow,
            scrollbar_width: style.scrollbar_width,
            contained: style.contain.contains_scrollable_overflow(),
        }
    }

    /// The space scroll bars take: across the axis that scrolls
    /// (`layout_oof_box`).
    pub(super) fn scrollbar_size(self) -> Size<f32> {
        let across = |axis: Overflow| {
            if axis == Overflow::Scroll {
                self.scrollbar_width
            } else {
                0.0
            }
        };
        Size {
            width: across(self.overflow.y),
            height: across(self.overflow.x),
        }
    }

    /// Whether the box's own overflow reaches past it in `axis`.
    fn propagates(self, axis: Overflow) -> bool {
        let scroller =
            self.overflow.x.is_scroll_container() || self.overflow.y.is_scroll_container();
        !scroller && !self.contained && axis == Overflow::Visible
    }
}

/// What a placed box adds to its containing block's scrollable
/// overflow, as Taffy's crate-private
/// `compute_scrollable_overflow_contribution` works it out, left to
/// right only: its location is taken from the area's `offset`.
pub(super) fn contribution(
    layout: &Layout,
    own: Own,
    offset: Point<f32>,
    in_scroll: bool,
) -> Rect<f32> {
    let Some((start, end)) = extent(layout, own) else {
        return Rect::ZERO;
    };
    let location = Point {
        x: layout.location.x - offset.x,
        y: layout.location.y - offset.y,
    };
    let reach = Rect {
        left: location.x + start.x,
        right: location.x + end.width,
        top: location.y + start.y,
        bottom: location.y + end.height,
    };
    let unreachable = reach.right <= 0.0 || reach.bottom <= 0.0;
    if in_scroll && unreachable {
        Rect::ZERO
    } else {
        reach
    }
}

/// How far the box and the overflow it lets out reach from its
/// location, before and past it; none when nothing past it has extent.
fn extent(layout: &Layout, own: Own) -> Option<(Point<f32>, Size<f32>)> {
    let (size, inner) = (layout.size, layout.scrollable_overflow_rect);
    let (x, y) = (
        own.propagates(own.overflow.x),
        own.propagates(own.overflow.y),
    );
    let end = Size {
        width: if x {
            size.width.max(inner.right)
        } else {
            size.width
        },
        height: if y {
            size.height.max(inner.bottom)
        } else {
            size.height
        },
    };
    if end.width <= 0.0 || end.height <= 0.0 {
        return None;
    }
    let start = Point {
        x: if x { 0.0_f32.min(inner.left) } else { 0.0 },
        y: if y { 0.0_f32.min(inner.top) } else { 0.0 },
    };
    Some((start, end))
}
