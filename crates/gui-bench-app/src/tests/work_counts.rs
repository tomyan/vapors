//! The work one update did, as the microbench pins it (entry 321, action
//! 174, layer 1 of `docs/perf/microbench.md`): the counts of [`Work`],
//! the failure lines a pin that differs gives, and the order rows' boxes
//! compared with a fresh layout. `filter_work.rs`, `layout_work.rs` and
//! `search_work.rs` pin scenarios with these.
use super::support::*;
use crate::app::Mounted;
pub(super) use crate::microbench::Work;

/// The order row's classes whose boxes are compared with a fresh layout
/// (`ui/order_row.wisp`).
const ROW_CLASSES: [&str; 9] = [
    "order-row",
    "cell",
    "order-number",
    "order-avatar",
    "order-name",
    "pill",
    "track",
    "fill",
    "order-amount",
];

/// The two page sizes every scenario is pinned at: twice the orders, so a
/// count that grows with the rows kept rather than the rows changed shows
/// as a difference between the two pins. Both put the orders list in lane
/// frames, as the benchmark's 3000 orders do: at 40 orders a hide leaves
/// 30 rows, the lane is not framed (`lanes_framed` 0, damage declined
/// `FramesMoved`) and every moved box is painted again, a case the
/// benchmark never meets.
pub(super) const FEW: usize = 80;
/// See [`FEW`].
pub(super) const MANY: usize = 160;

/// Where a scenario family's pins live and the tests that hold them, for
/// failure messages.
pub(super) struct Pins {
    /// The constants that hold the pins, as a reader would search for them.
    pub constants: &'static str,
    /// The file the constants are in.
    pub file: &'static str,
    /// The nextest filter that runs the family's tests.
    pub filter: &'static str,
}

impl Pins {
    fn command(&self) -> String {
        format!("cargo nextest run -p vapors-gui-bench-app {}", self.filter)
    }
}

/// One line per count of `seen` that differs from `pinned`, naming the
/// metric, both values, whether it rose or fell, the fix and the command
/// that reproduces it. A count can fall because a fast path was declined
/// (`children_edited` 1 to 0) as well as because work was saved, so a
/// fall is repinned only once the change is understood and the boxes
/// tests pass. A fall in a paint count also needs a pixel check: for the
/// click filter `gpu_filter_band_pixels` passing; the layout-reuse
/// scenarios have no pixel test, so a pixel comparison of that update
/// with a full draw first. `docs/perf/microbench.md` says what each count
/// means.
pub(super) fn differences(pins: &Pins, scenario: &str, pinned: &Work, seen: &Work) -> Vec<String> {
    let fix = format!(
        "fix: find what changed this update's work, or repin {} in {} and say in the commit \
         which counts moved and why (docs/perf/microbench.md)",
        pins.constants, pins.file
    );
    let command = pins.command();
    let differ = |((_, want), (_, got)): &((&str, usize), (&str, usize))| want != got;
    let pairs = pinned.named().into_iter().zip(seen.named());
    pairs
        .filter(differ)
        .map(|((name, want), (_, got))| {
            let hint = if got < want { "fell" } else { "rose" };
            format!(
                "{scenario}: {name} pinned {want}, seen {got} ({hint}); {fix}; reproduce: {command}"
            )
        })
        .collect()
}

/// Fails with every difference of every size at once, and the counts
/// seen, so one run gives all the values a repin needs.
pub(super) fn assert_pinned(
    pins: &Pins,
    scenario: &str,
    pinned: &[(usize, Work)],
    run: impl Fn(usize) -> Work,
) {
    let mut found = Vec::new();
    for (orders, pin) in pinned {
        let seen = run(*orders);
        assert_named_covers(pins, pin, &seen);
        let lines = differences(pins, &format!("{scenario}, {orders} orders"), pin, &seen);
        if !lines.is_empty() {
            found.extend(lines);
            found.push(format!("seen at {orders} orders: {seen:?}"));
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// [`differences`] reads the counts through `Work::named`; this holds it
/// to `Work`'s own equality, so a field left out of `named` fails here
/// when it differs from its pin.
fn assert_named_covers(pins: &Pins, pinned: &Work, seen: &Work) {
    assert_eq!(
        pinned == seen,
        differences(pins, "", pinned, seen).is_empty(),
        "Work::named leaves out a field of Work that differs: add it to `named` in \
         work_counts.rs, then rerun `{}`\npinned {pinned:?}\nseen {seen:?}",
        pins.command()
    );
}

/// Every box of [`ROW_CLASSES`], by class, in document order.
fn row_boxes(mounted: &Mounted) -> Vec<(&'static str, Vec<Rect>)> {
    let doc = mounted.document.borrow();
    let boxes = |class| {
        by_class(&doc, class)
            .into_iter()
            .map(|n| rect(&doc, n))
            .collect()
    };
    ROW_CLASSES
        .into_iter()
        .map(|class| (class, boxes(class)))
        .collect()
}

/// Fails naming the first class whose boxes after `change` differ from
/// those of `fresh`, a dashboard first laid out in the same state, with
/// the fix and the command.
pub(super) fn assert_same_boxes(pins: &Pins, change: &str, changed: &Mounted, fresh: &Mounted) {
    let (seen, want) = (row_boxes(changed), row_boxes(fresh));
    let first = seen.iter().zip(&want).find(|(a, b)| a != b);
    if let Some(((class, got), (_, expected))) = first {
        panic!(
            "the order rows' .{class} boxes after {change} differ from a fresh layout's: the \
             update left work undone or did it wrongly; fix the update so its boxes match, \
             then rerun `{}`\nafter {change}: {got:?}\nfresh: {expected:?}",
            pins.command()
        );
    }
}

#[path = "work_counts_tests.rs"]
mod tests;
