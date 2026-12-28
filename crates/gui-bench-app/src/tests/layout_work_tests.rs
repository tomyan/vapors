//! The pinned work of laying the orders out again with nothing changed,
//! with one name changed and narrower, and their boxes against a fresh
//! layout.
use super::*;
use crate::dashboard::WINDOW;
use crate::microbench::NARROW;
use crate::tests::work_counts::{FEW, MANY, assert_pinned, assert_same_boxes};

// Pinned from the first run on 781b98c1 with this file, 2026-12-18.
// Nothing changed: one layout call; every other pinned count is 0. A
// changed name: the same work at both sizes, so none of it grows with
// the other rows.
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
// RENAMED repinned with the customer cell a region, 2026-12-28: its
// avatar (a centred text item), its name and their two texts are members
// and not main-tree boxes. The changed name is a member's text, so at
// both sizes:
// - boxes_built 2 -> 1, boxes_placed 10 -> 8, boxes_painted 3 -> 1,
//   boxes_laid_out 21 -> 12, layout_calls 51 -> 35;
// - scene_items_built 1 -> 3, a rise: the one box painted again is the
//   cell, and a root's part holds its members' items, where the 3
//   boxes painted before held 1.
const RENAMED: [(usize, Work); 2] = [
    (
        FEW,
        Work {
            rows_shown: 80,
            elements_restyled: 0,
            boxes_built: 1,
            layout_calls: 35,
            boxes_laid_out: 12,
            children_edited: 0,
            children_edits_declined: 0,
            order_splices: 0,
            order_walks: 0,
            boxes_placed: 8,
            boxes_painted: 1,
            boxes_shifted: 0,
            scene_items_built: 3,
        },
    ),
    (
        MANY,
        Work {
            rows_shown: 160,
            elements_restyled: 0,
            boxes_built: 1,
            layout_calls: 35,
            boxes_laid_out: 12,
            children_edited: 0,
            children_edits_declined: 0,
            order_splices: 0,
            order_walks: 0,
            boxes_placed: 8,
            boxes_painted: 1,
            boxes_shifted: 0,
            scene_items_built: 3,
        },
    ),
];
// NARROWED's layout_calls repinned with compact regions (E559, lead
// E678), 2026-12-25: 2419 -> 2099 and 4579 -> 3939 against main
// bf39075b, 4 a row. Each row's amount cell stops fitting and is laid
// out again on both. Main asks its span and text again while laying it
// out (answered from their caches); as a region root it is answered from
// its kept shape with no member asked, no item sized and no member box
// built. Work not done, not moved: held in vapors-elements by
// layout/region_member_asks_tests.rs
// (a_narrowing_that_asks_kept_roots_again_sizes_no_item), 4 a row there
// too. Every other count is unchanged.
//
// Repinned again with the customer cell a region, 2026-12-28, at 80 and
// 160 orders: layout_calls 2099 -> 1299 and 3939 -> 2339 (10 a row),
// boxes_laid_out 518 -> 358 and 998 -> 678 (2 a row), boxes_placed
// 418 -> 338 and 738 -> 578 (1 a row). Every other count is unchanged.
const NARROWED: [(usize, Work); 2] = [
    (
        FEW,
        Work {
            rows_shown: 80,
            elements_restyled: 0,
            boxes_built: 0,
            layout_calls: 1299,
            boxes_laid_out: 358,
            children_edited: 0,
            children_edits_declined: 0,
            order_splices: 0,
            order_walks: 0,
            boxes_placed: 338,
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
            layout_calls: 2339,
            boxes_laid_out: 678,
            children_edited: 0,
            children_edits_declined: 0,
            order_splices: 0,
            order_walks: 0,
            boxes_placed: 578,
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
    let fresh = first_laid_out_at(FEW, WINDOW.0);

    // Then
    assert_same_boxes(&PINS, "nothing changed", &again, &fresh);
}

#[test]
fn a_changed_name_leaves_the_rows_where_a_fresh_layout_puts_them() {
    // Given
    let (_, renamed) = renamed(FEW);

    // When
    let fresh = first_laid_out_renamed(FEW);

    // Then
    assert_same_boxes(&PINS, "the name change", &renamed, &fresh);
}

#[test]
fn narrowing_leaves_the_rows_where_a_fresh_layout_puts_them() {
    // Given
    let (_, narrow) = narrowed(FEW);

    // When
    let fresh = first_laid_out_at(FEW, NARROW);

    // Then
    assert_same_boxes(&PINS, "the narrowing", &narrow, &fresh);
}
