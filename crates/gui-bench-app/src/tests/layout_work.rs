//! Layout reuse on the dashboard's orders (entry 321, action 174, layer 1
//! of `docs/perf/microbench.md`): the work of an update with nothing
//! changed, after one row's customer name changes, and after the window
//! narrows, pinned as `filter_work.rs` pins a click (`work_counts.rs`),
//! with every order row's boxes compared with a fresh layout in the same
//! state.
use super::support::*;
use super::work_counts::{Pins, Work};
use crate::app::{Mounted, mount};
use crate::microbench::{Scenario, rename_middle_row};

/// Where the layout pins live.
const PINS: Pins = Pins {
    constants: "UNCHANGED/RENAMED/NARROWED",
    file: "layout_work_tests.rs",
    filter: "layout_work",
};

/// The work of laying `orders` orders out again with nothing changed,
/// and the dashboard after it.
pub(super) fn unchanged(orders: usize) -> (Work, Mounted) {
    Scenario::Unchanged.prepare(orders).act_kept()
}

/// The work of laying `orders` orders out after the middle row's name
/// changed, and the dashboard after it.
pub(super) fn renamed(orders: usize) -> (Work, Mounted) {
    Scenario::Renamed.prepare(orders).act_kept()
}

/// The work of laying `orders` orders out narrowed, and the dashboard
/// after it.
pub(super) fn narrowed(orders: usize) -> (Work, Mounted) {
    Scenario::Narrowed.prepare(orders).act_kept()
}

/// `orders` orders first laid out `width` wide: nothing kept from
/// another state.
pub(super) fn first_laid_out_at(orders: usize, width: f32) -> Mounted {
    let mounted = mount(orders);
    refresh_at(&mounted, width);
    mounted
}

/// `orders` orders first laid out in the spec's window with the middle
/// row already renamed.
pub(super) fn first_laid_out_renamed(orders: usize) -> Mounted {
    let mounted = mount(orders);
    rename_middle_row(&mounted);
    refresh(&mounted);
    mounted
}

#[path = "layout_work_tests.rs"]
mod tests;
