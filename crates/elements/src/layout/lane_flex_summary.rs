//! A flex lane's summary of a run of items (`docs/plans/splice-
//! layout.md`, section 10.2): margins never collapse, so a run is the
//! sum of its items' margin-box sizes plus one gap between neighbours,
//! and the two sums Taffy 0.15.1 sizes a flex container's auto main
//! size from (`determine_container_main_size`, `compute/flexbox.rs`:
//! the definite-space branch at 1420-1560, the min- and max-content
//! branch at 1700-1715).

use super::lane_bounds::Bounds;
use super::lane_tree::Summary;

/// One item as flex layout laid it out.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FlexItem {
    pub(crate) margins: [f64; 2],
    pub(crate) size: f64,
    /// `max(flex_basis, min_size)` plus margins, floored at padding
    /// and border: its share of a container sized under definite space.
    pub(crate) basis: f64,
    /// Its share of a container sized under min- or max-content space:
    /// `flex_basis + flex_contribution + margin` (`flexbox.rs:1700-1715`),
    /// where for `flex-grow: 0` the contribution is the item's content
    /// contribution above its basis (`content_flex_fraction`,
    /// 1660-1670), and 0 when its scaled shrink factor is 0 (an inner
    /// flex basis of 0 under a clamped contribution): then this is the
    /// basis plus margins, not the content contribution. PR 3f computes
    /// it as Taffy does, per item.
    pub(crate) content: f64,
    /// Whether it would shrink were the column shorter than its items:
    /// its `flex-shrink` is above 0 and its minimum height below its
    /// hypothetical height (`lane_flex_answer.rs` declines then).
    pub(crate) shrinkable: bool,
    pub(crate) bounds: Bounds,
}

/// A run of a flex lane's items.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct FlexSummary(Option<FlexRun>);

#[derive(Clone, Copy, Debug, PartialEq)]
struct FlexRun {
    /// The items' margin-box sizes, summed.
    outer: f64,
    count: u32,
    /// The first item's start margin and the last item's end margin.
    leading: f64,
    trailing: f64,
    basis: f64,
    content: f64,
    shrinkable: bool,
    bounds: Bounds,
}

impl FlexSummary {
    /// `item`'s summary.
    pub(crate) fn leaf(item: FlexItem) -> Self {
        Self(Some(FlexRun {
            outer: item.margins[0] + item.size + item.margins[1],
            count: 1,
            leading: item.margins[0],
            trailing: item.margins[1],
            basis: item.basis,
            content: item.content,
            shrinkable: item.shrinkable,
            bounds: item.bounds,
        }))
    }

    /// The run's main size: its items' margin boxes and the gaps
    /// between them.
    pub(crate) fn outer(&self, gap: f64) -> f64 {
        self.0
            .map_or(0.0, |run| run.outer + gaps(gap, run.count - 1))
    }

    /// The first item's leading margin: where its border box starts.
    pub(crate) fn leading(&self) -> f64 {
        self.0.map_or(0.0, |run| run.leading)
    }

    /// Whether the run has no items.
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_none()
    }

    /// Whether some item would shrink.
    pub(crate) fn shrinkable(&self) -> bool {
        self.0.is_some_and(|run| run.shrinkable)
    }

    /// The base-size and content sums with their gaps.
    pub(crate) fn contributions(&self, gap: f64) -> [f64; 2] {
        self.0.map_or([0.0; 2], |run| {
            let gaps = gaps(gap, run.count - 1);
            [run.basis + gaps, run.content + gaps]
        })
    }
}

impl Summary for FlexSummary {
    // Inlined on request: `LaneTree::fold` calls this for every sum of
    // every node it refolds, and whether the compiler inlined it there
    // changed with unrelated edits to the crate. Left as a call it is
    // about 7 million instructions of a frame that hides 750 rows of a
    // 3,000-row list, a twentieth of the frame
    // (fable-review/slice13/DIAGNOSIS.md, "The hide level: found").
    #[inline]
    fn combine(&self, right: &Self, gap: f64) -> Self {
        let (Some(left), Some(right)) = (self.0, right.0) else {
            return Self(self.0.or(right.0));
        };
        let between = gaps(gap, left.count);
        let offset = left.outer - left.leading + between + right.leading;
        Self(Some(FlexRun {
            outer: left.outer + right.outer,
            count: left.count + right.count,
            leading: left.leading,
            trailing: right.trailing,
            basis: left.basis + right.basis,
            content: left.content + right.content,
            shrinkable: left.shrinkable || right.shrinkable,
            bounds: left.bounds.then(offset, &right.bounds),
        }))
    }

    /// The items' summed margin-box sizes and count.
    type Walk = (f64, u32);

    fn walk_from(left: &Self) -> (f64, u32) {
        left.0.map_or((0.0, 0), |left| (left.outer, left.count))
    }

    fn walk_step((outer, count): (f64, u32), leaf: &Self, gap: f64) -> (f64, (f64, u32)) {
        let Some(leaf) = leaf.0 else {
            return (outer + gaps(gap, count), (outer, count));
        };
        let start = outer + gaps(gap, count) + leaf.leading;
        (start, (outer + leaf.outer, count + leaf.count))
    }

    fn start_of(left: &Self, run: &Self, gap: f64) -> f64 {
        let leading = run.0.map_or(0.0, |run| run.leading);
        let before = left
            .0
            .map_or(0.0, |left| left.outer + gaps(gap, left.count));
        before + leading
    }

    fn bounds(&self) -> Bounds {
        self.0.map_or(Bounds::EMPTY, |run| run.bounds)
    }
}

/// `count` gaps.
fn gaps(gap: f64, count: u32) -> f64 {
    gap * f64::from(count)
}

#[cfg(test)]
#[path = "lane_flex_summary_tests.rs"]
mod tests;
