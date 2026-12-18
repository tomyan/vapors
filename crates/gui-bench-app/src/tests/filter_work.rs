//! The work a click on "Refunded" does, hide and show apart (entry 321,
//! action 174, layer 1 of `docs/perf/microbench.md`): the counts of
//! [`Work`] are pinned exactly at two page sizes, so any count that falls
//! fails as one that rises does, and every order row's border boxes must
//! equal those of a dashboard first shown in that filter state. The boxes
//! check layout and placement only; paint is held to a full draw by
//! `gpu_filter_band_pixels.rs` in the gpu tier.
//! Every fourth order from 1 is refunded: a hide takes out a quarter of
//! the rows, a show puts them back.
#![allow(clippy::float_cmp)] // whole pixels, compared exactly
use super::behaviour_top::centre_of;
use super::support::*;
use crate::app::{Mounted, mount};
use vapors_elements::UpdateCounts;

/// The refunded status's checkbox, as the benchmark clicks it.
const REFUNDED: usize = 3;

/// The order row's classes whose boxes are compared with a fresh layout
/// (`ui/order_row.wisp`).
const ROW_CLASSES: [&str; 6] = ["order-row", "cell", "order-avatar", "pill", "track", "fill"];

/// What one update did, of the counts the microbench gates on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Work {
    pub rows_shown: usize,
    pub elements_restyled: usize,
    pub boxes_built: usize,
    pub layout_calls: usize,
    pub boxes_laid_out: usize,
    pub children_edited: usize,
    pub children_edits_declined: usize,
    pub order_splices: usize,
    pub order_walks: usize,
    pub boxes_placed: usize,
    pub boxes_painted: usize,
    pub boxes_shifted: usize,
    pub scene_items_built: usize,
}

impl Work {
    fn of(rows_shown: usize, c: &UpdateCounts) -> Self {
        Work {
            rows_shown,
            elements_restyled: c.elements_restyled,
            boxes_built: c.boxes_built,
            layout_calls: c.layout_calls,
            boxes_laid_out: c.boxes_laid_out,
            children_edited: c.children_edited,
            children_edits_declined: c.children_edits_declined,
            order_splices: c.order_splices,
            order_walks: c.order_walks,
            boxes_placed: c.boxes_placed,
            boxes_painted: c.boxes_painted,
            boxes_shifted: c.boxes_shifted,
            scene_items_built: c.scene_items_built,
        }
    }

    /// Each count as (name, value), in declaration order.
    fn named(&self) -> [(&'static str, usize); 13] {
        [
            ("rows_shown", self.rows_shown),
            ("elements_restyled", self.elements_restyled),
            ("boxes_built", self.boxes_built),
            ("layout_calls", self.layout_calls),
            ("boxes_laid_out", self.boxes_laid_out),
            ("children_edited", self.children_edited),
            ("children_edits_declined", self.children_edits_declined),
            ("order_splices", self.order_splices),
            ("order_walks", self.order_walks),
            ("boxes_placed", self.boxes_placed),
            ("boxes_painted", self.boxes_painted),
            ("boxes_shifted", self.boxes_shifted),
            ("scene_items_built", self.scene_items_built),
        ]
    }
}

/// One line per count of `seen` that differs from `pinned`, naming the
/// metric, both values, whether it rose or fell, the fix and the command
/// that reproduces it. A count can fall because a fast path was declined
/// (`children_edited` 1 to 0) as well as because work was saved, so a
/// fall is repinned only once the change is understood, the boxes tests
/// pass and, for a paint count, `gpu_filter_band_pixels` passes;
/// `docs/perf/microbench.md` says what each count means.
pub(super) fn differences(scenario: &str, pinned: &Work, seen: &Work) -> Vec<String> {
    let command = "cargo nextest run -p vapors-gui-bench-app filter_work";
    let fix = "fix: find what changed this update's work, or repin HIDE/SHOW in \
               filter_work_tests.rs and say in the commit which counts moved and why \
               (docs/perf/microbench.md)";
    pinned
        .named()
        .into_iter()
        .zip(seen.named())
        .filter(|((_, want), (_, got))| want != got)
        .map(|((name, want), (_, got))| {
            let hint = if got < want { "fell" } else { "rose" };
            format!(
                "{scenario}: {name} pinned {want}, seen {got} ({hint}); {fix}; reproduce: {command}"
            )
        })
        .collect()
}

fn rows_shown(mounted: &Mounted) -> usize {
    by_class(&mounted.document.borrow(), "order-row").len()
}

fn clicked(mounted: &Mounted) -> Work {
    click(mounted, centre_of(mounted, "check", REFUNDED));
    let counts = mounted.document.borrow().update_counts();
    Work::of(rows_shown(mounted), &counts)
}

/// The work of a hide on `orders` orders, and the dashboard after it.
pub(super) fn hidden(orders: usize) -> (Work, Mounted) {
    let mounted = with_rows(orders);
    let hide = clicked(&mounted);
    (hide, mounted)
}

/// The work of the show after a hide, on `orders` orders, and the
/// dashboard after both.
pub(super) fn shown_again(orders: usize) -> (Work, Mounted) {
    let (_, mounted) = hidden(orders);
    let show = clicked(&mounted);
    (show, mounted)
}

/// A dashboard of `orders` orders first laid out with the refunded
/// orders shown or not: nothing in it kept from another state.
pub(super) fn first_shown(orders: usize, refunded_shown: bool) -> Mounted {
    let mounted = mount(orders);
    mounted.controls.shown[REFUNDED].set(refunded_shown);
    refresh(&mounted);
    mounted
}

/// Every box of [`ROW_CLASSES`], by class, in document order.
pub(super) fn row_boxes(mounted: &Mounted) -> Vec<(&'static str, Vec<Rect>)> {
    let doc = mounted.document.borrow();
    ROW_CLASSES
        .into_iter()
        .map(|class| {
            let boxes = by_class(&doc, class)
                .into_iter()
                .map(|node| rect(&doc, node));
            (class, boxes.collect())
        })
        .collect()
}

#[path = "filter_work_tests.rs"]
mod tests;
