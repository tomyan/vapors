//! The pinned work of a hide and of a show, and their boxes against a
//! fresh layout. The counts are exact: an update's counts repeat on
//! every run of one build (same-build spread recorded in
//! `docs/perf/microbench.md`).
use super::*;
use crate::tests::work_counts::{FEW, MANY, assert_pinned, assert_same_boxes};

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
// SHOW repinned with compact regions (E559, lead E678), 2026-12-25. Each
// order row's number and amount cells stand as row regions, whose 4
// members a row (a span and its text in each) are not main-tree boxes.
// Against main bf39075b, at 80 and 160 orders:
// - boxes_built 362 -> 282 and 722 -> 562 (4 a row put in): the build
//   guard builds them, counted by the regions' guard_member_boxes;
// - boxes_placed 371 -> 291 and 731 -> 571: the row program places them
//   in its record, counted by row_members_recorded;
// - boxes_painted 92 -> 72 (4 a row of the 5 rows painted): each root's
//   part paints them, counted by members_drawn; scene_items_built is
//   unchanged at 55.
// These pins read only the main tree's counts, so they cannot fail on
// member work. In vapors-elements, layout/region_bench_show_tests.rs
// holds the member side on this template with these numbers and amounts,
// the amounts without their thousands separator (not on this page: no
// keyed list, no dashboard, 48 rows): each of the
// three main-tree counts plus its member count equals the count with
// regions off, no member is built at an ask (member_builds,
// boxes_visited), and the asks and items sized (evaluations,
// row_items_sized) are 3 and 2 a row shown.
// - layout_calls 1019 -> 955 and 1850 -> 1794, boxes_laid_out 567 -> 560
//   and 969 -> 1031: no sum holds these. The members are not asked; each
//   root is asked in their place and its one text item sized once
//   (layout/region_member_asks_tests.rs). Main answers some number and
//   amount cells by copying an earlier row's cell whose text measures the
//   same; a region root is copied only when its strings are equal, which
//   no two rows' are here, so more roots are laid out than main lays out
//   cells: the +62 at 160 orders. The show's instructions against main,
//   judged build: -2.05% at 80 orders, -1.75% at 160, -1.06% at 3,000
//   (docs/perf/microbench.md, "Compact regions"). Follow-up kept there:
//   a root's answer reused across rows whose items measure the same.
const SHOW: [(usize, Work); 2] = [
    (
        FEW,
        Work {
            rows_shown: 80,
            elements_restyled: 263,
            boxes_built: 282,
            layout_calls: 955,
            boxes_laid_out: 560,
            children_edited: 1,
            children_edits_declined: 0,
            order_splices: 1,
            order_walks: 0,
            boxes_placed: 291,
            boxes_painted: 72,
            boxes_shifted: 0,
            scene_items_built: 55,
        },
    ),
    (
        MANY,
        Work {
            rows_shown: 160,
            elements_restyled: 523,
            boxes_built: 562,
            layout_calls: 1794,
            boxes_laid_out: 1031,
            children_edited: 1,
            children_edits_declined: 0,
            order_splices: 1,
            order_walks: 0,
            boxes_placed: 571,
            boxes_painted: 72,
            boxes_shifted: 0,
            scene_items_built: 55,
        },
    ),
];

#[test]
fn a_hide_does_its_pinned_work_at_each_size() {
    // Given, When, Then: a hide at each size
    assert_pinned(&PINS, "hide", &HIDE, |orders| hidden(orders).0);
}

#[test]
fn a_show_does_its_pinned_work_at_each_size() {
    // Given, When, Then: the show after a hide at each size
    assert_pinned(&PINS, "show", &SHOW, |orders| shown_again(orders).0);
}

#[test]
fn a_hide_leaves_the_rows_where_a_fresh_layout_puts_them() {
    // Given
    let (_, clicked) = hidden(FEW);

    // When
    let fresh = first_shown(FEW, false);

    // Then
    assert_same_boxes(&PINS, "the click", &clicked, &fresh);
}

#[test]
fn a_show_leaves_the_rows_where_a_fresh_layout_puts_them() {
    // Given
    let (_, clicked) = shown_again(FEW);

    // When
    let fresh = first_shown(FEW, true);

    // Then
    assert_same_boxes(&PINS, "the click", &clicked, &fresh);
}
