//! The work of typing z into the dashboard's search and of deleting it
//! again (action 178, layer 1 of `docs/perf/microbench.md`): the counts
//! of `Work` are pinned exactly at two page sizes, every order row's
//! boxes must equal those of a dashboard first shown with that query
//! (`work_counts.rs`), and the scenarios' deferred disposals must fall
//! outside the timed update.

use super::work_counts::{FEW, MANY, Pins, Work, assert_pinned, assert_same_boxes};
use crate::app::mount;
use crate::headless::refresh;
use crate::microbench::Scenario;

const PINS: Pins = Pins {
    constants: "SEARCH",
    file: "search_work.rs",
    filter: "search_work",
};

#[test]
fn search_work_matches_fresh_layout() {
    for (scenario, query) in [(Scenario::SearchType, "z"), (Scenario::SearchClear, "")] {
        for count in [FEW, MANY] {
            // Given
            let fresh = mount(count);
            fresh.search.set(query.into());
            refresh(&fresh);
            // When
            let (_, changed) = scenario.prepare(count).act_kept();
            // Then
            assert_same_boxes(&PINS, scenario.name(), &changed, &fresh);
        }
    }
}

// First pinned on main 0aef54a6, the same counts #756 measured on
// f844babe. No customer matches z.
const SEARCH_TYPE: Work = Work {
    rows_shown: 0,
    elements_restyled: 0,
    boxes_built: 3,
    layout_calls: 29,
    boxes_laid_out: 13,
    children_edited: 0,
    children_edits_declined: 1,
    order_splices: 0,
    order_walks: 1,
    boxes_placed: 21,
    boxes_painted: 14,
    boxes_shifted: 0,
    scene_items_built: 12,
};
// First pinned on main 0aef54a6. Against #756's values, measured on
// f844babe: boxes_built and boxes_placed are 320 and 640 lower,
// boxes_painted 76 and layout_calls 60 lower at both sizes, and
// boxes_laid_out 181 and 421 higher. Only 0aef54a6 was measured, so
// causes are inferred. #771 (compact regions) took 4 boxes a row out of
// SHOW's boxes_built and boxes_placed for the same order rows, as here,
// and lowered its boxes_painted (92 -> 72, 4 a painted row) and
// layout_calls (filter_work_tests.rs). Its boxes_laid_out moved -7 at 80
// orders and +62 at 160 there, so this scenario's boxes_laid_out rise is
// unexplained. A candidate, not measured: #771 copies a region root's
// answer only between rows whose strings are equal, so more roots are
// laid out than main laid out cells. The 15 merges #757 to #771 landed
// after f844babe and were not measured apart. A one-off GPU comparison at
// 0aef54a6 found the clear's frame equal to a full draw at 80 orders.
const SEARCH_CLEAR: [(usize, Work); 2] = [
    (
        FEW,
        Work {
            rows_shown: 80,
            elements_restyled: 1040,
            boxes_built: 1123,
            layout_calls: 3652,
            boxes_laid_out: 2097,
            children_edited: 1,
            children_edits_declined: 0,
            order_splices: 0,
            order_walks: 1,
            boxes_placed: 1141,
            boxes_painted: 280,
            boxes_shifted: 0,
            scene_items_built: 204,
        },
    ),
    (
        MANY,
        Work {
            rows_shown: 160,
            elements_restyled: 2080,
            boxes_built: 2243,
            layout_calls: 6523,
            boxes_laid_out: 3449,
            children_edited: 1,
            children_edits_declined: 0,
            order_splices: 0,
            order_walks: 1,
            boxes_placed: 2261,
            boxes_painted: 280,
            boxes_shifted: 0,
            scene_items_built: 204,
        },
    ),
];

#[test]
fn typing_removes_every_row_with_constant_layout_work() {
    assert_pinned(
        &PINS,
        "search-type",
        &[(FEW, SEARCH_TYPE), (MANY, SEARCH_TYPE)],
        |n| Scenario::SearchType.prepare(n).act().work(),
    );
}

#[test]
fn clearing_rebuilds_the_orders() {
    assert_pinned(&PINS, "search-clear", &SEARCH_CLEAR, |n| {
        Scenario::SearchClear.prepare(n).act().work()
    });
}

#[test]
fn type_holds_removed_rows_until_after_measurement() {
    // Given
    let prepared = Scenario::SearchType.prepare(FEW);
    // When
    let done = prepared.act();
    // Then: held while `done` keeps the app
    assert_eq!(vapors_signals::held_count(), FEW);
    // and dropping `done` drops its app, which turns holding off (vapors-app's
    // dropping_the_app_drops_held_disposals_and_stops_holding pins what
    // that drop releases)
    drop(done);
    assert_eq!(vapors_signals::held_count(), 0);
}

#[test]
fn clear_starts_after_the_previous_disposals() {
    // Given
    let scenario = Scenario::SearchClear;
    // When
    let prepared = scenario.prepare(FEW);
    // Then
    assert_eq!(vapors_signals::held_count(), 0);
    assert_eq!(prepared.document_held(), 0);
    drop(prepared);
}
