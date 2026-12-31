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
// HIDE repinned with off-screen rows deferred (E709), 2026-12-26. An
// order row no part of which shows is built as its own box alone
// (elements layout/row_defer.rs); 4 order rows meet the window here.
// - layout_calls 686 -> 74 and 1346 -> 74, boxes_laid_out 69 -> 44 and
//   129 -> 44, boxes_placed 72 -> 25 and 132 -> 25: the same at both
//   sizes, where each grew with the rows kept.
// - boxes_built 2 -> 16, boxes_painted 2 -> 16, scene_items_built
//   4 -> 14: 14 more built and painted, one order row's boxes
//   (BOXES_PER_ORDER in search_vacate.rs), as the rows after a hidden
//   one move up into the window.
// HIDE repinned with main's status-cell regions (#786) merged,
// 2026-12-28, at both sizes: boxes_built 16 -> 14, boxes_placed
// 25 -> 23, boxes_painted 16 -> 14 (the order row moving into the window
// is 12 boxes, its pill and the pill's text region members);
// layout_calls 74 -> 61 and boxes_laid_out 44 -> 37, the same at both
// sizes, so from the rows meeting the window, not the deferred rows: the
// status cells' members are laid out by the row program, not asked as
// boxes. With the compiler's status-cell hints withdrawn on this tree
// every pin before this repin holds again, in both modes.
// HIDE and SHOW repinned with main's customer-cell regions (#790)
// merged, 2026-12-28. The order row built in the window is 8 boxes, not
// 12: its avatar, name and their two texts are region members. At both
// sizes: boxes_built, boxes_placed and boxes_painted -4 (hide 14 -> 10,
// 23 -> 19, 14 -> 10; show 34 -> 30 and 54 -> 50, 43 -> 39 and 63 -> 59,
// 19 -> 15); layout_calls -21 (hide 61 -> 40, show 121 -> 100 and
// 181 -> 160) and boxes_laid_out -15 (hide 37 -> 22, show 77 -> 62 and
// 117 -> 102), the same at both sizes, from the rows meeting the window.
// With the compiler's centred-text hints withdrawn on this tree every
// pin before this repin holds again, in both modes.
// HIDE and SHOW repinned with compact rows selected by default,
// 2026-12-31: an order row that meets the window and the selection rules
// is a compact row, one box (its root) where an ordinary row is 8, its
// members laid out by the row program and painted with the root. Every
// count fell; none rose. At both sizes:
// - hide: boxes_built, boxes_placed and boxes_painted -7 (10 -> 3,
//   19 -> 12, 10 -> 3): the order row moving into the window is 1 box;
//   layout_calls 40 -> 18 and boxes_laid_out 22 -> 10, from the rows
//   meeting the window.
// - show: boxes_built, boxes_placed and boxes_painted -7 (30 -> 23 and
//   50 -> 43, 39 -> 32 and 59 -> 52, 15 -> 8), the row built in the
//   window 1 box; layout_calls -22 (100 -> 78, 160 -> 138) and
//   boxes_laid_out -12 (62 -> 50, 102 -> 90), the same at both sizes;
//   elements_restyled 263 -> 23 and 523 -> 43, 12 fewer for each of the
//   20 and 40 rows put in: their members take their template's kept
//   styles, so only each row's root is restyled.
const HIDE: [(usize, Work); 2] = [
    (
        FEW,
        Work {
            rows_shown: 60,
            elements_restyled: 11,
            boxes_built: 3,
            layout_calls: 18,
            boxes_laid_out: 10,
            children_edited: 1,
            children_edits_declined: 0,
            order_splices: 1,
            order_walks: 0,
            boxes_placed: 12,
            boxes_painted: 3,
            boxes_shifted: 0,
            scene_items_built: 14,
        },
    ),
    (
        MANY,
        Work {
            rows_shown: 120,
            elements_restyled: 11,
            boxes_built: 3,
            layout_calls: 18,
            boxes_laid_out: 10,
            children_edited: 1,
            children_edits_declined: 0,
            order_splices: 1,
            order_walks: 0,
            boxes_placed: 12,
            boxes_painted: 3,
            boxes_shifted: 0,
            scene_items_built: 14,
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
// SHOW repinned with off-screen rows deferred (E709), 2026-12-26: a
// row put in off screen is one box. Against the pins before, at 80 and
// 160 orders: boxes_built 282 -> 36 and 562 -> 56, boxes_placed
// 291 -> 45 and 571 -> 65, boxes_laid_out 560 -> 84 and 1031 -> 124:
// each now grows by 1 a row put in (20 more rows put in at 160 orders);
// layout_calls 955 -> 134 and 1794 -> 194, 3 a row put in;
// boxes_painted 72 -> 21 and scene_items_built 55 -> 20, the same at
// both sizes. elements_restyled is unchanged: every row put in is
// styled.
// SHOW repinned with main's status-cell regions (#786) merged,
// 2026-12-28, at 80 and 160 orders: boxes_built 36 -> 34 and 56 -> 54,
// boxes_placed 45 -> 43 and 65 -> 63, boxes_painted 21 -> 19 (2 boxes
// of the row built in the window are region members); layout_calls
// 134 -> 121 and 194 -> 181, boxes_laid_out 84 -> 77 and 124 -> 117,
// the same drop at both sizes, from the rows meeting the window. With
// the status-cell hints withdrawn every pin before this repin holds.
const SHOW: [(usize, Work); 2] = [
    (
        FEW,
        Work {
            rows_shown: 80,
            elements_restyled: 23,
            boxes_built: 23,
            layout_calls: 78,
            boxes_laid_out: 50,
            children_edited: 1,
            children_edits_declined: 0,
            order_splices: 1,
            order_walks: 0,
            boxes_placed: 32,
            boxes_painted: 8,
            boxes_shifted: 0,
            scene_items_built: 20,
        },
    ),
    (
        MANY,
        Work {
            rows_shown: 160,
            elements_restyled: 43,
            boxes_built: 43,
            layout_calls: 138,
            boxes_laid_out: 90,
            children_edited: 1,
            children_edits_declined: 0,
            order_splices: 1,
            order_walks: 0,
            boxes_placed: 52,
            boxes_painted: 8,
            boxes_shifted: 0,
            scene_items_built: 20,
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
