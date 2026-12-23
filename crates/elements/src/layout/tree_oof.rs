//! Absolute boxes placed by their left and top insets without Taffy's
//! out-of-flow pass (entry 321, L4). Taffy's `layout_oof_box` resolves
//! every inset, alignment and sizing keyword of a box; a box whose style
//! sets only lengths, with `left` and `top` given and `right`, `bottom`,
//! the min and max sizes and the aspect ratio auto, needs only the
//! arithmetic here, which follows `taffy::compute::oof` (0.15.1, pinned
//! by `=` in the workspace Cargo.toml) step for step so the results are
//! the same values. A Taffy upgrade must diff that file again; the
//! oracle (`tree_oof_tests.rs`) compares the two over a table of styles.
//! A container with any claimed box outside that case, not left to
//! right, a grid, or claiming fixed boxes, is placed by
//! `compute_oof_layout` whole.

use taffy::{
    CoreStyle, Direction, Layout, LayoutContainingBlock, LayoutInput, LayoutOutput,
    LayoutPartialTree, MaybeMath, NodeId, OofCandidate, OofCandidates, OofPositioningArea, Point,
    Position, Rect, RunMode, Size,
};

use super::BoxTree;
use overflow::{Own, contribution};
use resolve::{Resolved, is_simple, layout_input, resolve};

/// The containing block a container places its boxes against: its
/// area, what it claims, and whether it scrolls.
struct Container {
    area: OofPositioningArea,
    claims: taffy::ContainingBlockClaims,
    in_scroll: bool,
}

impl BoxTree<'_> {
    /// Places the out-of-flow boxes `id` claims from `output`, as
    /// `compute_oof_layout` would, and says so; false, having changed
    /// nothing, when there are none or any is outside the simple case.
    pub(super) fn place_oof_directly(&mut self, id: NodeId, output: &mut LayoutOutput) -> bool {
        let Some(container) = self.plain_container(id, output) else {
            return false;
        };
        let candidates = output.oof_candidates.take();
        self.place_claimed(id, &candidates, &container, output);
        true
    }

    /// `id` as a containing block, when its candidates may be placed
    /// directly: some candidates, all it claims simple, left to right,
    /// not a grid, and claiming no fixed box.
    ///
    /// Claiming no fixed box, it claims none of what a placed box
    /// surfaces: an absolute box claims every absolute box below it, so
    /// it surfaces only fixed ones (`Sweep::surface`). No `taffy::Style`
    /// claims fixed boxes today (taffy 0.15.1 `CoreStyle::is_containing_block`
    /// answers `fixed: false`); the check keeps this rule if one ever
    /// does. A grid is refused
    /// because Taffy places a box in one against its grid area once
    /// `get_detailed_layout_info` answers `Grid`; the box tree does not
    /// implement it today, so Taffy uses the area as here.
    fn plain_container(&self, id: NodeId, output: &LayoutOutput) -> Option<Container> {
        let area = output.oof_positioning_area?;
        let style = self.get_core_container_style(id);
        let claims = style.is_containing_block();
        let plain = style.direction == Direction::Ltr
            && !crate::style::is_grid(style.display)
            && !claims.fixed;
        let candidates = output.oof_candidates.as_slice();
        if !plain || candidates.is_empty() || !self.all_simple(candidates, claims) {
            return None;
        }
        let in_scroll =
            style.overflow.x.is_scroll_container() || style.overflow.y.is_scroll_container();
        Some(Container {
            area,
            claims,
            in_scroll,
        })
    }

    /// Whether every candidate `claims` names is a simple absolute box.
    fn all_simple(
        &self,
        candidates: &[OofCandidate],
        claims: taffy::ContainingBlockClaims,
    ) -> bool {
        candidates.iter().all(|candidate| {
            !claims.for_position(candidate.position)
                || (candidate.position == Position::Absolute
                    && is_simple(self.get_oof_item_style(candidate.node)))
        })
    }

    /// Places the claimed candidates in order, passes the rest on in
    /// `output`, and records the placed ones as `id`'s hoisted boxes.
    fn place_claimed(
        &mut self,
        id: NodeId,
        candidates: &OofCandidates,
        container: &Container,
        output: &mut LayoutOutput,
    ) {
        let mut sweep = Sweep::default();
        let mut claimed = Vec::with_capacity(candidates.as_slice().len());
        for candidate in candidates {
            if container.claims.for_position(candidate.position) {
                claimed.push(candidate.node);
                self.place_one(candidate, container, &mut sweep);
            } else {
                sweep.unclaimed.push(*candidate);
            }
        }
        self.lane_counts.boxes_placed_directly += claimed.len();
        self.clear_hoisted_children(id);
        self.add_hoisted_children(id, &claimed);
        output.oof_candidates = sweep.passed_on();
        output.scrollable_overflow_rect = output.scrollable_overflow_rect.union(sweep.overflow);
    }

    /// Places one simple absolute box, as `layout_oof_box` does, and
    /// adds its overflow and the candidates it surfaced to `sweep`.
    fn place_one(&mut self, candidate: &OofCandidate, container: &Container, sweep: &mut Sweep) {
        let style = self.get_oof_item_style(candidate.node);
        let resolved = resolve(style, container.area.size);
        let own = Own::of(style);
        let (layout, surfaced) = self.placed_layout(candidate, &resolved, own, container.area);
        self.set_unrounded_layout(candidate.node, &layout);
        sweep.surface(surfaced, layout.location);
        let offset = container.area.offset;
        let reach = contribution(&layout, own, offset, container.in_scroll);
        sweep.overflow = sweep.overflow.union(reach);
    }

    /// A simple box's layout, laid out at its final size, and the
    /// candidates its subtree surfaced.
    fn placed_layout(
        &mut self,
        candidate: &OofCandidate,
        resolved: &Resolved,
        own: Own,
        area: OofPositioningArea,
    ) -> (Layout, OofCandidates) {
        let size = self.final_size(candidate.node, resolved, area.size);
        let ask = layout_input(size.map(Some), resolved, area.size);
        let mut output = self.compute_child_layout(candidate.node, ask);
        let location = Point {
            x: resolved.inset.x + resolved.margin.left + area.offset.x,
            y: resolved.inset.y + resolved.margin.top + area.offset.y,
        };
        let layout = Layout {
            order: candidate.order,
            size,
            scrollable_overflow_rect: output.scrollable_overflow_rect,
            scrollbar_size: own.scrollbar_size(),
            location,
            padding: resolved.padding,
            border: resolved.border,
            margin: resolved.margin,
        };
        (layout, output.oof_candidates.take())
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
/// passes on, those the placed boxes surfaced, and the placed boxes'
/// scrollable overflow.
struct Sweep {
    unclaimed: OofCandidates,
    surfaced: OofCandidates,
    overflow: Rect<f32>,
}

impl Default for Sweep {
    fn default() -> Self {
        Self {
            unclaimed: OofCandidates::new(),
            surfaced: OofCandidates::new(),
            overflow: Rect::ZERO,
        }
    }
}

impl Sweep {
    /// Candidates a placed box at `location` surfaced, made relative to
    /// its container.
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
        self.surfaced.append(&mut surfaced);
    }

    /// The candidates passed on: the container's own unclaimed ones,
    /// then the surfaced ones, as Taffy's work list passes them.
    fn passed_on(&mut self) -> OofCandidates {
        let mut passed_on = std::mem::take(&mut self.unclaimed);
        passed_on.append(&mut self.surfaced);
        passed_on
    }
}

#[path = "tree_oof_overflow.rs"]
mod overflow;
#[path = "tree_oof_resolve.rs"]
mod resolve;

#[cfg(test)]
#[path = "tree_oof_tests.rs"]
mod tests;
