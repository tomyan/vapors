//! The microbench's scenarios (`docs/perf/microbench.md`): one update of
//! the dashboard each, prepared apart from that update so a caller can
//! count or time the update alone. The unit tests pin each scenario's
//! [`Work`] (`tests/filter_work.rs`, `tests/layout_work.rs`), and
//! vapors-perf's `vapors-microbench` counts its instructions and times it.
use crate::app::Mounted;
use crate::headless::{centre_of, click, refresh, refresh_at, with_rows};
pub use crate::microbench_rename::Search;
#[cfg(test)]
pub(crate) use crate::microbench_rename::rename_middle_row;
use crate::microbench_rename::{middle_name_text, set_long_name};
pub use crate::microbench_work::Work;
use vapors_dom::NodeId;

/// The refunded status's checkbox, as the benchmark clicks it.
pub(crate) const REFUNDED: usize = 3;

/// The window width the narrowing lays out at: 80 px under the spec's
/// 1280 (`dashboard::WINDOW`).
pub(crate) const NARROW: f32 = 1200.0;

/// One update the microbench measures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scenario {
    /// A click on "Refunded" that hides the refunded orders (every fourth
    /// from 1).
    Hide,
    /// The click after a hide, which shows them again.
    Show,
    /// The dashboard laid out again with nothing changed.
    Unchanged,
    /// The middle order row's customer name set to a longer one.
    Renamed,
    /// The window narrowed from the spec's 1280 px to [`NARROW`].
    Narrowed,
}

impl Scenario {
    /// Every scenario, in the order the microbench reports them.
    pub const ALL: [Self; 5] = [
        Self::Hide,
        Self::Show,
        Self::Unchanged,
        Self::Renamed,
        Self::Narrowed,
    ];

    /// The scenario's name, as reports and failure lines print it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Hide => "hide",
            Self::Show => "show",
            Self::Unchanged => "unchanged",
            Self::Renamed => "renamed",
            Self::Narrowed => "narrowed",
        }
    }

    /// The dashboard of `orders` orders mounted, laid out and brought to
    /// the state just before the scenario's update (for a show, hidden).
    #[must_use]
    pub fn prepare(self, orders: usize) -> Prepared {
        let mounted = with_rows(orders);
        if self == Self::Show {
            click_refunded(&mounted);
        }
        let update = match self {
            Self::Hide | Self::Show => Update::ClickRefunded,
            Self::Unchanged => Update::Refresh,
            Self::Renamed => Update::Rename(middle_name_text(&mounted)),
            Self::Narrowed => Update::Narrow,
        };
        Prepared { update, mounted }
    }
}

/// A scenario's update, with what it acts on already found: the search
/// for the row to rename walks every row, and is no part of the update.
enum Update {
    ClickRefunded,
    Refresh,
    /// The name's text node, which gets the long name.
    Rename(NodeId),
    Narrow,
}

/// A dashboard just before its scenario's update.
pub struct Prepared {
    update: Update,
    mounted: Mounted,
}

impl Prepared {
    /// Makes the scenario's update and nothing else, so a caller can
    /// count or time this call alone; [`Done::work`] reads its work after.
    #[must_use]
    pub fn act(self) -> Done {
        let mounted = self.mounted;
        match self.update {
            Update::ClickRefunded => click_refunded(&mounted),
            Update::Refresh => refresh(&mounted),
            Update::Rename(text) => {
                set_long_name(&mounted, text);
                refresh(&mounted);
            }
            Update::Narrow => refresh_at(&mounted, NARROW),
        }
        Done { mounted }
    }

    /// Makes the scenario's update; its work and the dashboard after it,
    /// for the unit tests' boxes checks.
    #[cfg(test)]
    pub(crate) fn act_kept(self) -> (Work, Mounted) {
        let done = self.act();
        (done.work(), done.mounted)
    }
}

/// A dashboard just after its scenario's update.
pub struct Done {
    mounted: Mounted,
}

impl Done {
    /// The work the update did.
    #[must_use]
    pub fn work(&self) -> Work {
        Work::last(&self.mounted)
    }
}

fn click_refunded(mounted: &Mounted) {
    click(mounted, centre_of(mounted, "check", REFUNDED));
}

#[cfg(test)]
#[path = "tests/microbench_rename_tests.rs"]
mod tests;
