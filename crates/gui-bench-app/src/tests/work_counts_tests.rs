//! The failure lines a pin that differs gives.
use super::*;

const PINS: Pins = Pins {
    constants: "HIDE/SHOW",
    file: "filter_work_tests.rs",
    filter: "filter_work",
};

const PINNED: Work = Work {
    rows_shown: 60,
    elements_restyled: 11,
    boxes_built: 2,
    layout_calls: 686,
    boxes_laid_out: 69,
    children_edited: 1,
    children_edits_declined: 0,
    order_splices: 1,
    order_walks: 0,
    boxes_placed: 72,
    boxes_painted: 2,
    boxes_shifted: 0,
    scene_items_built: 4,
};

#[test]
fn a_count_that_differs_names_the_metric_both_values_the_fix_and_the_command() {
    // Given
    let seen = Work {
        boxes_laid_out: PINNED.boxes_laid_out + 7,
        ..PINNED
    };

    // When
    let found = differences(&PINS, "hide, 80 orders", &PINNED, &seen);

    // Then
    assert_eq!(
        found,
        vec![
            "hide, 80 orders: boxes_laid_out pinned 69, seen 76 (rose); fix: find what changed \
             this update's work, or repin HIDE/SHOW in filter_work_tests.rs and say in the \
             commit which counts moved and why (docs/perf/microbench.md); reproduce: cargo \
             nextest run -p vapors-gui-bench-app filter_work"
                .to_owned()
        ]
    );
}

#[test]
fn equal_counts_give_no_lines() {
    // Given, When
    let found = differences(&PINS, "hide, 80 orders", &PINNED, &PINNED);

    // Then
    assert_eq!(found, Vec::<String>::new());
}
