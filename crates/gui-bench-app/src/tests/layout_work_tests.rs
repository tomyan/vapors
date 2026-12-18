//! The pinned work of laying the orders out again with nothing changed,
//! with one name changed and narrower, and their boxes against a fresh
//! layout.
use super::*;
use crate::dashboard::WINDOW;
use crate::tests::work_counts::{assert_pinned, assert_same_boxes};

/// The page sizes `filter_work_tests.rs` uses, for the same reason:
/// twice the orders, both in lane frames.
const FEW: usize = 80;
const MANY: usize = 160;

// Pinned from the first run on 781b98c1 with this file, 2026-12-18.
// Nothing changed: one layout call and no other work. A changed name:
// the same work at both sizes, so none of it grows with the other rows.
// Narrowing: every row is laid out again, so the work grows with the rows
// (boxes_laid_out +800 and layout_calls +3120 for 80 more rows);
// boxes_shifted stays 128.
const UNCHANGED: [(usize, Work); 2] = [
    (
        FEW,
        Work {
            rows_shown: 80,
            elements_restyled: 0,
            boxes_built: 0,
            layout_calls: 1,
            boxes_laid_out: 0,
            children_edited: 0,
            children_edits_declined: 0,
            order_splices: 0,
            order_walks: 0,
            boxes_placed: 0,
            boxes_painted: 0,
            boxes_shifted: 0,
            scene_items_built: 0,
        },
    ),
    (
        MANY,
        Work {
            rows_shown: 160,
            elements_restyled: 0,
            boxes_built: 0,
            layout_calls: 1,
            boxes_laid_out: 0,
            children_edited: 0,
            children_edits_declined: 0,
            order_splices: 0,
            order_walks: 0,
            boxes_placed: 0,
            boxes_painted: 0,
            boxes_shifted: 0,
            scene_items_built: 0,
        },
    ),
];
const RENAMED: [(usize, Work); 2] = [
    (
        FEW,
        Work {
            rows_shown: 80,
            elements_restyled: 0,
            boxes_built: 2,
            layout_calls: 51,
            boxes_laid_out: 21,
            children_edited: 0,
            children_edits_declined: 0,
            order_splices: 0,
            order_walks: 0,
            boxes_placed: 10,
            boxes_painted: 3,
            boxes_shifted: 0,
            scene_items_built: 1,
        },
    ),
    (
        MANY,
        Work {
            rows_shown: 160,
            elements_restyled: 0,
            boxes_built: 2,
            layout_calls: 51,
            boxes_laid_out: 21,
            children_edited: 0,
            children_edits_declined: 0,
            order_splices: 0,
            order_walks: 0,
            boxes_placed: 10,
            boxes_painted: 3,
            boxes_shifted: 0,
            scene_items_built: 1,
        },
    ),
];
const NARROWED: [(usize, Work); 2] = [
    (
        FEW,
        Work {
            rows_shown: 80,
            elements_restyled: 0,
            boxes_built: 0,
            layout_calls: 3458,
            boxes_laid_out: 880,
            children_edited: 0,
            children_edits_declined: 0,
            order_splices: 0,
            order_walks: 0,
            boxes_placed: 588,
            boxes_painted: 99,
            boxes_shifted: 128,
            scene_items_built: 101,
        },
    ),
    (
        MANY,
        Work {
            rows_shown: 160,
            elements_restyled: 0,
            boxes_built: 0,
            layout_calls: 6578,
            boxes_laid_out: 1680,
            children_edited: 0,
            children_edits_declined: 0,
            order_splices: 0,
            order_walks: 0,
            boxes_placed: 1068,
            boxes_painted: 179,
            boxes_shifted: 128,
            scene_items_built: 181,
        },
    ),
];

#[test]
fn an_update_with_nothing_changed_does_its_pinned_work_at_each_size() {
    // Given, When, Then
    assert_pinned(&PINS, "unchanged", &UNCHANGED, |orders| unchanged(orders).0);
}

#[test]
fn an_update_after_one_name_changed_does_its_pinned_work_at_each_size() {
    // Given, When, Then
    assert_pinned(&PINS, "renamed", &RENAMED, |orders| renamed(orders).0);
}

#[test]
fn an_update_after_narrowing_does_its_pinned_work_at_each_size() {
    // Given, When, Then
    assert_pinned(&PINS, "narrowed", &NARROWED, |orders| narrowed(orders).0);
}

#[test]
fn nothing_changed_leaves_the_rows_where_a_fresh_layout_puts_them() {
    // Given
    let (_, again) = unchanged(FEW);

    // When
    let fresh = first_laid_out(FEW, false, WINDOW.0);

    // Then
    assert_same_boxes(&PINS, "nothing changed", &again, &fresh);
}

#[test]
fn a_changed_name_leaves_the_rows_where_a_fresh_layout_puts_them() {
    // Given
    let (_, renamed) = renamed(FEW);

    // When
    let fresh = first_laid_out(FEW, true, WINDOW.0);

    // Then
    assert_same_boxes(&PINS, "the name change", &renamed, &fresh);
}

#[test]
fn narrowing_leaves_the_rows_where_a_fresh_layout_puts_them() {
    // Given
    let (_, narrow) = narrowed(FEW);

    // When
    let fresh = first_laid_out(FEW, false, NARROW);

    // Then
    assert_same_boxes(&PINS, "the narrowing", &narrow, &fresh);
}
