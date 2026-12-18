//! Layout reuse on the dashboard's orders (entry 321, action 174, layer 1
//! of `docs/perf/microbench.md`): the work of an update with nothing
//! changed, after one row's customer name changes, and after the window
//! narrows, pinned as `filter_work.rs` pins a click (`work_counts.rs`),
//! with every order row's boxes compared with a fresh layout in the same
//! state.
use super::support::*;
use super::work_counts::{Pins, Work};
use crate::app::{Mounted, mount};
use vapors_dom::Dom;

/// Where the layout pins live.
const PINS: Pins = Pins {
    constants: "UNCHANGED/RENAMED/NARROWED",
    file: "layout_work_tests.rs",
    filter: "layout_work",
};

/// The middle row's new customer name: longer than any the dashboard
/// has, so its cell is wider and the name's text is laid out again.
const LONG_NAME: &str = "Alexandria Montgomery-Smythe";

/// The window width after the narrowing: 80 px under the spec's 1280
/// (`dashboard::WINDOW`).
pub(super) const NARROW: f32 = 1200.0;

/// Sets the middle order row's customer name to [`LONG_NAME`].
fn rename_middle_row(mounted: &Mounted) {
    let mut doc = mounted.document.borrow_mut();
    let names = by_class(&doc, "order-name");
    let name = names[names.len() / 2];
    let text = doc
        .children(name)
        .into_iter()
        .next()
        .expect("the name's text");
    doc.set_text(text, LONG_NAME);
}

/// The work of laying `orders` orders out again with nothing changed,
/// and the dashboard after it.
pub(super) fn unchanged(orders: usize) -> (Work, Mounted) {
    let mounted = with_rows(orders);
    refresh(&mounted);
    (Work::last(&mounted), mounted)
}

/// The work of laying `orders` orders out after the middle row's name
/// changed, and the dashboard after it.
pub(super) fn renamed(orders: usize) -> (Work, Mounted) {
    let mounted = with_rows(orders);
    rename_middle_row(&mounted);
    refresh(&mounted);
    (Work::last(&mounted), mounted)
}

/// The work of laying `orders` orders out [`NARROW`], and the dashboard
/// after it.
pub(super) fn narrowed(orders: usize) -> (Work, Mounted) {
    let mounted = with_rows(orders);
    refresh_at(&mounted, NARROW);
    (Work::last(&mounted), mounted)
}

/// `orders` orders first laid out `width` wide, the middle row renamed
/// first when `rename` is set: nothing kept from another state.
pub(super) fn first_laid_out(orders: usize, rename: bool, width: f32) -> Mounted {
    let mounted = mount(orders);
    if rename {
        rename_middle_row(&mounted);
    }
    refresh_at(&mounted, width);
    mounted
}

#[path = "layout_work_tests.rs"]
mod tests;
