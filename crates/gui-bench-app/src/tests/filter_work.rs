//! The work a click on "Refunded" does, hide and show apart (entry 321,
//! action 174, layer 1 of `docs/perf/microbench.md`): the counts of
//! `Work` are pinned exactly at two page sizes, so any count that falls
//! fails as one that rises does, and every order row's border boxes must
//! equal those of a dashboard first shown in that filter state
//! (`work_counts.rs`). The boxes check layout and placement only; paint
//! is held to a full draw by `gpu_filter_band_pixels.rs` (at 120 orders)
//! in the gpu tier.
//! Every fourth order from 1 is refunded: a hide takes out a quarter of
//! the rows, a show puts them back.
use super::behaviour_top::centre_of;
use super::support::*;
use super::work_counts::{Pins, Work};
use crate::app::{Mounted, mount};

/// The refunded status's checkbox, as the benchmark clicks it.
const REFUNDED: usize = 3;

/// Where the hide and show pins live.
const PINS: Pins = Pins {
    constants: "HIDE/SHOW",
    file: "filter_work_tests.rs",
    filter: "filter_work",
};

fn clicked(mounted: &Mounted) -> Work {
    click(mounted, centre_of(mounted, "check", REFUNDED));
    Work::last(mounted)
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

#[path = "filter_work_tests.rs"]
mod tests;
