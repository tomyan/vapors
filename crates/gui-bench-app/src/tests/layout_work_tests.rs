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
// RENAMED repinned with off-screen rows deferred, 2026-12-26.
// The middle row is off screen at both sizes and is its own box alone
// (elements layout/row_defer.rs): the name's box is not built or laid
// out, and the row's box is built again and its record taken again.
// boxes_built 2 -> 1, layout_calls 51 -> 1, boxes_laid_out 21 -> 0,
// boxes_placed 10 -> 7, boxes_painted 3 -> 1. A name changed in a row
// on screen is not pinned on this page; elements holds it against a
// full build (layout/row_defer_steps_tests.rs).
// RENAMED with main's customer-cell regions (#790) merged, 2026-12-28:
// unchanged from the off-screen rows pins above. The renamed row is off
// screen and deferred, so the region members' changes do not reach it;
// scene_items_built stays 1 (main's 3 is for a row painted again).
const RENAMED: [(usize, Work); 2] = [
    (
        FEW,
        Work {
            rows_shown: 80,
            elements_restyled: 0,
            boxes_built: 1,
            layout_calls: 1,
            boxes_laid_out: 0,
            children_edited: 0,
            children_edits_declined: 0,
            order_splices: 0,
            order_walks: 0,
            boxes_placed: 7,
            boxes_painted: 1,
            boxes_shifted: 0,
            scene_items_built: 1,
        },
    ),
    (
        MANY,
        Work {
            rows_shown: 160,
            elements_restyled: 0,
            boxes_built: 1,
            layout_calls: 1,
            boxes_laid_out: 0,
            children_edited: 0,
            children_edits_declined: 0,
            order_splices: 0,
            order_walks: 0,
            boxes_placed: 7,
            boxes_painted: 1,
            boxes_shifted: 0,
            scene_items_built: 1,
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
// NARROWED repinned with off-screen rows deferred, 2026-12-26:
// layout_calls 2099 -> 427 and 3939 -> 507, boxes_laid_out 518 -> 138
// and 998 -> 218, boxes_placed 418 -> 190 and 738 -> 270. Each grows by
// 1 a row between the sizes, where layout_calls grew by 23 a row and
// boxes_laid_out by 6: a row off screen is one box, laid out once.
// NARROWED repinned with main's customer-cell regions (#790) merged,
// 2026-12-28, at 80 and 160 orders: layout_calls 427 -> 387 and
// 507 -> 467, boxes_laid_out 138 -> 130 and 218 -> 210, boxes_placed
// 190 -> 186 and 270 -> 266: the same at both sizes, from the rows
// meeting the window (the deferred rows lay out their own box alone).
// With the centred-text hints withdrawn every pin before holds.
// NARROWED repinned with compact rows selected by default, 2026-12-31,
// at 80 and 160 orders. An order row in the window is a compact row: one
// box, its members laid out by the row program. Fell, the same at both
// sizes: layout_calls -48 (387 -> 339, 467 -> 419), boxes_laid_out -12
// (130 -> 118, 210 -> 198), boxes_placed -8 (186 -> 178, 266 -> 258).
// Rose: scene_items_built +36 (101 -> 137, 181 -> 217). The 4 order rows
// in the window are repainted because narrowing changes their rect; a
// compact row's members have no boxes, so their 9 items (the number's
// text, the avatar's circle and initials, the name, the status pill and
// its label, the amount bar's track and fill, the amount's text) are
// part of the root's paint and are built again with it, where an
// ordinary row repaints only its root's border and keeps its members'
// items. 4 rows x 9 items. Rows of nodes built 101 and 181 (the pins
// before this repin, measured with them). To be
// retired back to those counts by keeping a compact row's member items
// across a repaint of its root that only moves or resizes it.
// NARROWED repinned with mixed compact regions, 2027-01-02, at 80 and
// 160 orders: boxes_shifted fell 128 -> 119 at both sizes, every other
// count unchanged. The sidebar is not instanceable as a whole (its nav
// is a block), so its brand and user cells now mount as compact
// regions of their own. The 9 boxes below those two roots (the brand's
// logo and text; the user's avatar, the names' box, the name and the
// role, and their 3 texts) are now members held by the instances, with
// no box of their own to shift.
const NARROWED: [(usize, Work); 2] = [
    (
        FEW,
        Work {
            rows_shown: 80,
            elements_restyled: 0,
            boxes_built: 0,
            layout_calls: 339,
            boxes_laid_out: 118,
            children_edited: 0,
            children_edits_declined: 0,
            order_splices: 0,
            order_walks: 0,
            boxes_placed: 178,
            boxes_painted: 99,
            boxes_shifted: 119,
            scene_items_built: 137,
        },
    ),
    (
        MANY,
        Work {
            rows_shown: 160,
            elements_restyled: 0,
            boxes_built: 0,
            layout_calls: 419,
            boxes_laid_out: 198,
            children_edited: 0,
            children_edits_declined: 0,
            order_splices: 0,
            order_walks: 0,
            boxes_placed: 258,
            boxes_painted: 179,
            boxes_shifted: 119,
            scene_items_built: 217,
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
