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
//
// Repinned again with rounded pills as row items (E752), 2026-12-27.
// Each row's status cell stands as a row region too: its pill, rounded
// and in the row program's shape, and the pill's text are its 2 members.
// Against main 95601c86, at 80 and 160 orders:
// - boxes_built 282 -> 242 and 562 -> 482, boxes_placed 291 -> 251 and
//   571 -> 491 (2 a row put in);
// - boxes_painted 72 -> 62 (2 a row of the 5 rows painted);
//   scene_items_built is unchanged at 55;
// - layout_calls 955 -> 929 and 1794 -> 1768, boxes_laid_out 560 -> 544
//   and 1031 -> 1015: 26 and 16 fewer at both sizes; no sum holds these.
// With the status cells' hints withdrawn in the same build every count
// is the earlier pin, so the status cell is the whole of the change. The
// shown orders are all refunded and their status cells hold one string,
// so one is built and each other copies its record: the test named above
// holds each main-tree count plus its member count plus the copied
// members to the count with regions off, with 5 asks a row built.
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
//
// Repinned again with the customer cell a region, 2026-12-28. Its avatar
// (a centred text item), its name and their two texts are 4 members a
// row. At 80 and 160 orders:
// - boxes_built 242 -> 162 and 482 -> 322, boxes_placed 251 -> 171 and
//   491 -> 331 (4 a row put in);
// - boxes_painted 62 -> 42 (4 a row of the 5 rows painted);
//   scene_items_built is unchanged at 55;
// - layout_calls 929 -> 515 and 1768 -> 1015, boxes_laid_out 544 -> 250
//   and 1015 -> 482: no sum holds these.
const SHOW: [(usize, Work); 2] = [
    (
        FEW,
        Work {
            rows_shown: 80,
            elements_restyled: 263,
            boxes_built: 162,
            layout_calls: 515,
            boxes_laid_out: 250,
            children_edited: 1,
            children_edits_declined: 0,
            order_splices: 1,
            order_walks: 0,
            boxes_placed: 171,
            boxes_painted: 42,
            boxes_shifted: 0,
            scene_items_built: 55,
        },
    ),
    (
        MANY,
        Work {
            rows_shown: 160,
            elements_restyled: 523,
            boxes_built: 322,
            layout_calls: 1015,
            boxes_laid_out: 482,
            children_edited: 1,
            children_edits_declined: 0,
            order_splices: 1,
            order_walks: 0,
            boxes_placed: 331,
            boxes_painted: 42,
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
