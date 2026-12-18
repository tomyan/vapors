//! Absolute boxes placed by their left and top insets without Taffy's
//! out-of-flow pass (entry 321, L4). Taffy's `layout_oof_box` resolves
//! every inset, alignment and sizing keyword of a box; a box whose style
//! sets only lengths, with `left` and `top` given and `right`, `bottom`,
//! the min and max sizes and the aspect ratio auto, needs only the
//! arithmetic below, which follows `taffy::compute::oof` (0.15.1) step
//! for step so the results are the same values. A container with any
//! claimed box outside that case, not left to right, or claiming fixed
//! boxes, is placed by `compute_oof_layout` whole. `tree_oof_tests.rs` holds the two equal
//! over a table of styles.

use taffy::{
    CoreStyle, Direction, Layout, LayoutContainingBlock, LayoutInput, LayoutOutput,
    LayoutPartialTree, MaybeMath, NodeId, OofCandidate, OofCandidates, OofPositioningArea,
    Overflow, Point, Position, Rect, RunMode, Size,
};

use super::BoxTree;
use resolve::{Resolved, is_simple, layout_input, resolve};

impl BoxTree<'_> {
    /// Places the out-of-flow boxes `id` claims from `output`, as
    /// `compute_oof_layout` would, and says so; false, having changed
    /// nothing, when there are none or any is outside the simple case.
    pub(super) fn place_oof_directly(&mut self, id: NodeId, output: &mut LayoutOutput) -> bool {
        let Some(area) = output.oof_positioning_area else {
            return false;
        };
        let container = self.get_core_container_style(id);
        let claims = container.is_containing_block();
        // Claiming no fixed box, the container claims none of what a
        // placed box surfaces: an absolute box claims every absolute
        // box below it, so it surfaces only fixed ones (`Sweep::surface`).
        let plain = container.direction == Direction::Ltr && !claims.fixed;
        if !plain || output.oof_candidates.is_empty() {
            return false;
        }
        let candidates = output.oof_candidates.take();
        if !self.all_simple(candidates.as_slice(), |position| {
            claims.for_position(position)
        }) {
            output.oof_candidates = candidates;
            return false;
        }
        self.place_claimed(id, &candidates, area, output);
        true
    }

    /// Whether every candidate `claimed` names is a simple absolute box.
    fn all_simple(&self, candidates: &[OofCandidate], claimed: impl Fn(Position) -> bool) -> bool {
        candidates.iter().all(|candidate| {
            !claimed(candidate.position)
                || (candidate.position == Position::Absolute
                    && is_simple(&self.boxes[usize::from(candidate.node)].style))
        })
    }

    /// Places the claimed candidates in order, passes the rest on in
    /// `output`, and records the placed ones as `id`'s hoisted boxes.
    fn place_claimed(
        &mut self,
        id: NodeId,
        candidates: &OofCandidates,
        area: OofPositioningArea,
        output: &mut LayoutOutput,
    ) {
        let claims = self.get_core_container_style(id).is_containing_block();
        let claimed = |candidate: &&OofCandidate| claims.for_position(candidate.position);
        let mut sweep = Sweep::default();
        for candidate in candidates.iter().filter(|c| !claimed(c)) {
            sweep.unclaimed.push(*candidate);
        }
        let scroll = self.get_core_container_style(id).overflow;
        let in_scroll = scroll.x.is_scroll_container() || scroll.y.is_scroll_container();
        for candidate in candidates.iter().filter(claimed) {
            self.place_one(candidate, area, in_scroll, &mut sweep);
        }
        self.clear_hoisted_children(id);
        let placed = candidates
            .iter()
            .filter(claimed)
            .map(|c| usize::from(c.node));
        self.boxes[usize::from(id)].hoisted.extend(placed);
        output.oof_candidates = sweep.unclaimed;
        output.scrollable_overflow_rect = output.scrollable_overflow_rect.union(sweep.overflow);
    }

    /// Places one simple absolute box, as `layout_oof_box` does, and
    /// adds its overflow and the candidates it surfaced to `sweep`.
    fn place_one(
        &mut self,
        candidate: &OofCandidate,
        area: OofPositioningArea,
        in_scroll: bool,
        sweep: &mut Sweep,
    ) {
        let node = candidate.node;
        let style = &self.boxes[usize::from(node)].style;
        let resolved = resolve(style, area.size);
        let (overflow, scrollbar_width, contain) =
            (style.overflow, style.scrollbar_width, style.contain);
        let size = self.final_size(node, &resolved, area.size);
        let mut output =
            self.compute_child_layout(node, layout_input(size.map(Some), &resolved, area.size));
        let location = Point {
            x: resolved.inset.x + resolved.margin.left + area.offset.x,
            y: resolved.inset.y + resolved.margin.top + area.offset.y,
        };
        let layout = Layout {
            order: candidate.order,
            size,
            scrollable_overflow_rect: output.scrollable_overflow_rect,
            scrollbar_size: scrollbar_size(overflow, scrollbar_width),
            location,
            padding: resolved.padding,
            border: resolved.border,
            margin: resolved.margin,
        };
        self.set_unrounded_layout(node, &layout);
        sweep.surface(output.oof_candidates.take(), location);
        let relative = Point {
            x: location.x - area.offset.x,
            y: location.y - area.offset.y,
        };
        let contribution = overflow_contribution(
            relative,
            &layout,
            (overflow, contain.contains_scrollable_overflow()),
            in_scroll,
        );
        sweep.overflow = sweep.overflow.union(contribution);
    }

    /// The box's border-box size: the size its style gives, else
    /// measured in the space its insets leave, as `layout_oof_box`
    /// sizes a box with no stretched axis.
    fn final_size(&mut self, node: NodeId, resolved: &Resolved, area: Size<f32>) -> Size<f32> {
        let size =
            if let (Some(width), Some(height)) = (resolved.known.width, resolved.known.height) {
                Size { width, height }
            } else {
                let ask = LayoutInput {
                    run_mode: RunMode::ComputeSize,
                    ..layout_input(resolved.known, resolved, area)
                };
                resolved
                    .known
                    .unwrap_or(self.compute_child_layout(node, ask).size)
            };
        size.maybe_clamp(resolved.min, Size::NONE)
    }
}

/// What placing a container's candidates gathers: the candidates it
/// passes on and the placed boxes' scrollable overflow.
struct Sweep {
    unclaimed: OofCandidates,
    overflow: Rect<f32>,
}

impl Default for Sweep {
    fn default() -> Self {
        Self {
            unclaimed: OofCandidates::new(),
            overflow: Rect::ZERO,
        }
    }
}

impl Sweep {
    /// Candidates a placed box at `location` surfaced, made relative to
    /// its container and passed on after the container's own unclaimed
    /// ones, as Taffy's work list passes them.
    fn surface(&mut self, mut surfaced: OofCandidates, location: Point<f32>) {
        surfaced.translate(location);
        for candidate in &surfaced {
            assert_eq!(
                candidate.position,
                Position::Fixed,
                "an absolute box surfaced an absolute box below it, which it claims itself; \
                 `cargo test -p vapors-elements tree_oof` reproduces it"
            );
        }
        self.unclaimed.append(&mut surfaced);
    }
}

/// The space scroll bars take: across the axis that scrolls.
fn scrollbar_size(overflow: Point<Overflow>, width: f32) -> Size<f32> {
    Size {
        width: if overflow.y == Overflow::Scroll {
            width
        } else {
            0.0
        },
        height: if overflow.x == Overflow::Scroll {
            width
        } else {
            0.0
        },
    }
}

/// What a placed box at `location` adds to its containing block's
/// scrollable overflow, as Taffy's crate-private
/// `compute_scrollable_overflow_contribution` works it out (left to
/// right only). `own` is the box's overflow and whether its
/// containment contains its overflow.
fn overflow_contribution(
    location: Point<f32>,
    layout: &Layout,
    own: (Point<Overflow>, bool),
    in_scroll: bool,
) -> Rect<f32> {
    let (overflow, contained) = own;
    let scroller = overflow.x.is_scroll_container() || overflow.y.is_scroll_container();
    let propagates = |axis: Overflow| !scroller && !contained && axis == Overflow::Visible;
    let (size, inner) = (layout.size, layout.scrollable_overflow_rect);
    let (x, y) = (propagates(overflow.x), propagates(overflow.y));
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
        return Rect::ZERO;
    }
    let start = Point {
        x: if x { 0.0_f32.min(inner.left) } else { 0.0 },
        y: if y { 0.0_f32.min(inner.top) } else { 0.0 },
    };
    let contribution = Rect {
        left: location.x + start.x,
        right: location.x + end.width,
        top: location.y + start.y,
        bottom: location.y + end.height,
    };
    let unreachable = contribution.right <= 0.0 || contribution.bottom <= 0.0;
    if in_scroll && unreachable {
        Rect::ZERO
    } else {
        contribution
    }
}

#[path = "tree_oof_resolve.rs"]
mod resolve;

#[cfg(test)]
#[path = "tree_oof_tests.rs"]
mod tests;
