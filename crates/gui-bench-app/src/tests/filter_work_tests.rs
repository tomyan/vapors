//! The pinned work of a hide and of a show, and their boxes against a
//! fresh layout. The counts are exact: an update's counts repeat on
//! every run of one build (same-build spread recorded in
//! `docs/perf/microbench.md`).
use super::*;

/// The two page sizes: twice the orders, so a count that grows with the
/// rows kept rather than the rows changed shows as a difference between
/// the two pins. Both put the orders list in lane frames, as the
/// benchmark's 3000 orders do: at 40 orders a hide leaves 30 rows, the
/// lane is not framed (`lanes_framed` 0, damage declined `FramesMoved`)
/// and every moved box is painted again, a case the benchmark never meets.
const FEW: usize = 80;
const MANY: usize = 160;

// Pinned from the first run on af767492 with this file, 2026-12-18.
// Between the sizes a hide grows only where kept rows are asked again
// (layout_calls +660, boxes_laid_out and boxes_placed +60 for 60 more
// rows kept); a show restyles and builds for the 20 more rows it puts in
// (restyled +260, built +360), and its layout_calls grow by 831 and
// boxes_laid_out by 402, more than the boxes it builds. A repin says
// which count moved and why.
const HIDE: [(usize, Work); 2] = [
    (
        FEW,
        Work {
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
        },
    ),
    (
        MANY,
        Work {
            rows_shown: 120,
            elements_restyled: 11,
            boxes_built: 2,
            layout_calls: 1346,
            boxes_laid_out: 129,
            children_edited: 1,
            children_edits_declined: 0,
            order_splices: 1,
            order_walks: 0,
            boxes_placed: 132,
            boxes_painted: 2,
            boxes_shifted: 0,
            scene_items_built: 4,
        },
    ),
];
const SHOW: [(usize, Work); 2] = [
    (
        FEW,
        Work {
            rows_shown: 80,
            elements_restyled: 263,
            boxes_built: 362,
            layout_calls: 1019,
            boxes_laid_out: 567,
            children_edited: 1,
            children_edits_declined: 0,
            order_splices: 1,
            order_walks: 0,
            boxes_placed: 371,
            boxes_painted: 92,
            boxes_shifted: 0,
            scene_items_built: 55,
        },
    ),
    (
        MANY,
        Work {
            rows_shown: 160,
            elements_restyled: 523,
            boxes_built: 722,
            layout_calls: 1850,
            boxes_laid_out: 969,
            children_edited: 1,
            children_edits_declined: 0,
            order_splices: 1,
            order_walks: 0,
            boxes_placed: 731,
            boxes_painted: 92,
            boxes_shifted: 0,
            scene_items_built: 55,
        },
    ),
];

/// Fails with every difference of every size at once, and the counts
/// seen, so one run gives all the values a repin needs.
fn assert_pinned(scenario: &str, pins: [(usize, Work); 2], run: impl Fn(usize) -> Work) {
    let mut found = Vec::new();
    for (orders, pinned) in pins {
        let seen = run(orders);
        assert_named_covers(&pinned, &seen);
        let lines = differences(&format!("{scenario}, {orders} orders"), &pinned, &seen);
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
fn assert_named_covers(pinned: &Work, seen: &Work) {
    assert_eq!(
        pinned == seen,
        differences("", pinned, seen).is_empty(),
        "Work::named leaves out a field of Work that differs: add it to `named` in \
         filter_work.rs, then rerun `cargo nextest run -p vapors-gui-bench-app filter_work`\n\
         pinned {pinned:?}\nseen {seen:?}"
    );
}

#[test]
fn a_hide_does_its_pinned_work_at_each_size() {
    // Given, When, Then: a hide at each size
    assert_pinned("hide", HIDE, |orders| hidden(orders).0);
}

#[test]
fn a_show_does_its_pinned_work_at_each_size() {
    // Given, When, Then: the show after a hide at each size
    assert_pinned("show", SHOW, |orders| shown_again(orders).0);
}

/// Fails naming the first class whose boxes differ, the fix and the command.
fn assert_same_boxes(clicked: &Mounted, fresh: &Mounted) {
    let (seen, want) = (row_boxes(clicked), row_boxes(fresh));
    let first = seen.iter().zip(&want).find(|(a, b)| a != b);
    if let Some(((class, got), (_, expected))) = first {
        panic!(
            "the order rows' .{class} boxes after the click differ from a fresh layout's: \
             the click left work undone or did it wrongly; fix the update so its boxes match, \
             then rerun `cargo nextest run -p vapors-gui-bench-app filter_work`\n\
             after the click: {got:?}\nfresh: {expected:?}"
        );
    }
}

#[test]
fn a_hide_leaves_the_rows_where_a_fresh_layout_puts_them() {
    // Given
    let (_, clicked) = hidden(FEW);

    // When
    let fresh = first_shown(FEW, false);

    // Then
    assert_same_boxes(&clicked, &fresh);
}

#[test]
fn a_show_leaves_the_rows_where_a_fresh_layout_puts_them() {
    // Given
    let (_, clicked) = shown_again(FEW);

    // When
    let fresh = first_shown(FEW, true);

    // Then
    assert_same_boxes(&clicked, &fresh);
}

#[test]
fn a_count_that_differs_names_the_metric_both_values_and_the_command() {
    // Given
    let pinned = HIDE[0].1;
    let seen = Work {
        boxes_laid_out: pinned.boxes_laid_out + 7,
        ..pinned
    };

    // When
    let found = differences("hide, 80 orders", &pinned, &seen);

    // Then
    assert_eq!(
        found,
        vec![
            "hide, 80 orders: boxes_laid_out pinned 69, seen 76 (rose); fix: find what changed this update's \
             work, or repin HIDE/SHOW in filter_work_tests.rs and say in the commit which \
             counts moved and why (docs/perf/microbench.md); reproduce: cargo nextest run -p \
             vapors-gui-bench-app filter_work"
                .to_owned()
        ]
    );
}
