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

// Measured on f844babe with these scenarios. No customer matches z.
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
const SEARCH_CLEAR: [(usize, Work); 2] = [
    (
        FEW,
        Work {
            rows_shown: 80,
            elements_restyled: 1040,
            boxes_built: 1443,
            layout_calls: 3712,
            boxes_laid_out: 1916,
            children_edited: 1,
            children_edits_declined: 0,
            order_splices: 0,
            order_walks: 1,
            boxes_placed: 1461,
            boxes_painted: 356,
            boxes_shifted: 0,
            scene_items_built: 204,
        },
    ),
    (
        MANY,
        Work {
            rows_shown: 160,
            elements_restyled: 2080,
            boxes_built: 2883,
            layout_calls: 6583,
            boxes_laid_out: 3028,
            children_edited: 1,
            children_edits_declined: 0,
            order_splices: 0,
            order_walks: 1,
            boxes_placed: 2901,
            boxes_painted: 356,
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
    // Then
    assert_eq!(vapors_signals::held_count(), FEW);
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
    drop(prepared);
}
