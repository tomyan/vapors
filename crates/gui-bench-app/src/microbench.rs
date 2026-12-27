//! The microbench's scenarios (`docs/perf/microbench.md`): one update of
//! the dashboard each, prepared apart from that update so a caller can
//! count or time the update alone. The unit tests pin each scenario's
//! [`Work`] (`tests/filter_work.rs`, `tests/layout_work.rs`,
//! `tests/search_work.rs`), and
//! vapors-perf's `vapors-microbench` counts its instructions and times it.
use crate::app::Mounted;
use crate::headless::{by_class, centre_of, click, refresh, refresh_at, with_rows};
pub use crate::microbench_work::Work;
use vapors_dom::Dom;

/// The refunded status's checkbox, as the benchmark clicks it.
pub(crate) const REFUNDED: usize = 3;

/// The window width the narrowing lays out at: 80 px under the spec's
/// 1280 (`dashboard::WINDOW`).
pub(crate) const NARROW: f32 = 1200.0;

/// The middle row's new customer name: longer than any the dashboard
/// generates, so its cell is wider and the name's text is laid out again.
const LONG_NAME: &str = "Alexandria Montgomery-Smythe";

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
    /// Insert z into the focused search field.
    SearchType,
    /// Delete that z after the previous frame's cleanup.
    SearchClear,
}

impl Scenario {
    /// Every scenario, in the order the microbench reports them.
    pub const ALL: [Self; 7] = [
        Self::Hide,
        Self::Show,
        Self::Unchanged,
        Self::Renamed,
        Self::Narrowed,
        Self::SearchType,
        Self::SearchClear,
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
            Self::SearchType => "search-type",
            Self::SearchClear => "search-clear",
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
        let app = matches!(self, Self::SearchType | Self::SearchClear)
            .then(|| prepare_search(&mounted, self));
        Prepared {
            app,
            scenario: self,
            mounted,
        }
    }
}

/// A dashboard just before its scenario's update.
pub struct Prepared {
    app: Option<vapors_app::ElementsApp>,
    scenario: Scenario,
    mounted: Mounted,
}

impl Prepared {
    /// Makes the scenario's update and nothing else, so a caller can
    /// count or time this call alone; [`Done::work`] reads its work after.
    #[must_use]
    pub fn act(self) -> Done {
        let mounted = self.mounted;
        match self.scenario {
            Scenario::Hide | Scenario::Show => click_refunded(&mounted),
            Scenario::SearchType => edit_search(&mounted, "", "z"),
            Scenario::SearchClear => edit_search(&mounted, "z", ""),
            Scenario::Unchanged => refresh(&mounted),
            Scenario::Renamed => {
                rename_middle_row(&mounted);
                refresh(&mounted);
            }
            Scenario::Narrowed => refresh_at(&mounted, NARROW),
        }
        Done {
            mounted,
            _app: self.app,
        }
    }

    /// Makes the scenario's update; its work and the dashboard after it,
    /// for the unit tests' boxes checks.
    #[cfg(test)]
    pub(crate) fn act_kept(self) -> (Work, Mounted) {
        let done = self.act();
        (done.work(), done.mounted)
    }

    /// The freed nodes and used-style ids the document still holds, for
    /// the unit tests' check that a setup drained them.
    #[cfg(test)]
    pub(crate) fn document_held(&self) -> usize {
        self.mounted.document.borrow().held_count()
    }
}

/// A dashboard just after its scenario's update.
pub struct Done {
    // Keep deferred destruction outside the timed interval.
    _app: Option<vapors_app::ElementsApp>,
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

/// Sets the middle order row's customer name to [`LONG_NAME`].
pub(crate) fn rename_middle_row(mounted: &Mounted) {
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

fn prepare_search(mounted: &Mounted, scenario: Scenario) -> vapors_app::ElementsApp {
    let app = vapors_app::ElementsApp::new(mounted.document.clone());
    click(mounted, centre_of(mounted, "search-input", 0));
    if scenario == Scenario::SearchClear {
        edit_search(mounted, "", "z");
        // Model an idle interval between keys. Drain the same queues as drawn and tasks_woken.
        assert!(
            !vapors_signals::reclaim(usize::MAX),
            "draining the signals' disposals held new ones; fix prepare_search's drain \
             (cargo nextest run -p vapors-gui-bench-app search_work)"
        );
        assert!(
            !mounted.document.borrow_mut().reclaim(usize::MAX),
            "draining the document's freed nodes held new ones; fix prepare_search's drain \
             (cargo nextest run -p vapors-gui-bench-app search_work)"
        );
    }
    app
}

fn edit_search(mounted: &Mounted, before: &str, text: &str) {
    let edit = vapors_elements::TextEdit {
        before: before.into(),
        text: text.into(),
        selection: (text.len(), text.len()),
        composing: None,
    };
    vapors_elements::Document::text_edited(&mounted.document, &edit)
        .expect("search must accept the edit (cargo test -p vapors-gui-bench-app search_work)");
    refresh(mounted);
}
