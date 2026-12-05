//! How many times a width change asks each row of a list whose
//! container, a flex column, asks the list its height before laying it
//! out (entry 238, action 70). The column asks twice, under max-content
//! and under min-content space along it, with the same width. The
//! list's lane, written at the old width, fills a lane aside for the
//! first and answers the second from it (`lane_aside.rs`). The layout
//! that follows takes that lane for its own where the list is a block
//! container, and asks again only the rows that read the height bases,
//! which the query did not have. Three asks of every row before #675,
//! two after it, one now.
#![allow(clippy::float_cmp)] // whole pixels, compared exactly

use crate::support;

use support::column_list_page::{column_list, per_row};

const WIDER: (f32, f32) = (400.0, 600.0);

#[test]
fn both_containers_are_laid_out_by_lanes() {
    // Given, When
    let page = column_list(4, "", WIDER.0);
    let counts = page.update_at(WIDER.1);

    // Then: the column and the list, and nothing handed to Taffy
    assert!(counts.lanes >= 2, "{counts:#?}");
    assert_eq!(counts.lanes_declined, 0, "{counts:#?}");
    assert_eq!(page.rect(page.rows[3]), [0.0, 60.0, 600.0, 20.0]);
}

#[test]
fn a_width_change_asks_each_row_once_and_lays_it_out_once() {
    // Given, When
    let per_row = per_row("", WIDER);

    // Then: the first height query asks every row; the second is
    // answered from the first; the layout takes the lane the query
    // filled and asks no row again
    assert_eq!((per_row.asked, per_row.laid_out), (1, 1));
}

#[test]
fn a_row_that_reads_the_height_bases_is_asked_again_at_the_layout() {
    // Given: a list as tall as the column, which the layout knows and
    // the height query does not; with and without a row of half of it
    let list = ".list { flex: 1 1 0px; }";
    let half = format!("{list} .row:first-child {{ height: 50%; }}");
    let asked = |css: &str| {
        let page = column_list(6, css, WIDER.0);
        let counts = page.update_at(WIDER.1);
        page.assert_fresh_at(WIDER.1, css);
        counts.lane_children_asked
    };

    // When, Then: one ask more, of the one row that reads the height
    assert_eq!(asked(&half), asked(list) + 1);
}

#[test]
fn a_reader_whose_height_changes_with_the_width_follows_it() {
    // Given: the column's top padding is a tenth of its width, so the
    // list, which takes the rest of 300 px, and the row of half of it
    // are shorter in a wider window
    let css = "body { box-sizing: border-box; padding-top: 10%; } \
               .list { flex: 1 1 0px; } .row:first-child { height: 50%; }";
    let page = column_list(4, css, WIDER.0);
    assert_eq!(page.rect(page.rows[0]), [0.0, 40.0, 400.0, 130.0]);

    // When
    let counts = page.update_at(WIDER.1);

    // Then: half of 240 px, and the next row after it
    assert_eq!(page.rect(page.rows[0]), [0.0, 60.0, 600.0, 120.0]);
    assert_eq!(page.rect(page.rows[1]), [0.0, 180.0, 600.0, 20.0]);
    assert_eq!(counts.lanes_declined, 0, "{counts:#?}");
    page.assert_fresh_at(WIDER.1, "wider, the list shorter");
}

#[test]
fn a_flex_column_list_is_asked_as_before() {
    // Given, When: the list a flex column, whose items are asked with
    // the column's height at the layout, readers of it or not
    let per_row = per_row(".list { display: flex; flex-direction: column; }", WIDER);

    // Then: the query and the layout each ask every row
    assert_eq!(per_row.asked, 2);
}

#[test]
fn a_child_that_reads_the_height_bases_is_as_a_fresh_layout_has_it() {
    // Given: the list's height is the column's 300 px, so a row of
    // half the list is asked with a height base
    let css = ".list { flex: 1 1 0px; } .row:first-child { height: 50%; }";
    let page = column_list(4, css, WIDER.0);
    assert_eq!(page.rect(page.rows[0]), [0.0, 0.0, 400.0, 150.0]);

    // When
    page.update_at(WIDER.1);

    // Then
    assert_eq!(page.rect(page.rows[0]), [0.0, 0.0, 600.0, 150.0]);
    assert_eq!(page.rect(page.rows[1]), [0.0, 150.0, 600.0, 20.0]);
    page.assert_fresh_at(WIDER.1, "wider, a row of half the list");
}

#[test]
fn a_first_layout_asks_each_row_three_times_too() {
    // Given, When: nothing written yet, so no ask is answered aside:
    // the lane itself answers each, and asks every row built in this
    // update again each time
    let first = |rows: usize| column_list(rows, "", 400.0).doc.borrow().update_counts();
    let (few, many) = (first(4), first(12));

    // Then: per row more, three asks and two layouts
    let asked = many.lane_children_asked - few.lane_children_asked;
    let laid_out = many.boxes_laid_out - few.boxes_laid_out;
    assert_eq!((asked, laid_out), (3 * 8, 2 * 8));
}

#[test]
fn a_row_changed_with_the_width_is_as_a_fresh_layout_has_it() {
    // Given
    let page = column_list(6, "", WIDER.0);

    // When: the third row is 10 px taller, and the window wider
    page.set_class(page.rows[2], "row tall");
    page.update_at(WIDER.1);

    // Then
    assert_eq!(page.rect(page.rows[2]), [0.0, 40.0, 600.0, 30.0]);
    assert_eq!(page.rect(page.rows[3]), [0.0, 70.0, 600.0, 20.0]);
    page.assert_fresh_at(WIDER.1, "a taller row, then wider");
}

#[test]
fn a_drag_of_widths_is_as_a_fresh_layout_has_it_at_each() {
    // Given
    let page = column_list(6, "", WIDER.0);

    // When, Then: each width on the kept document, before the
    // comparison forgets what it kept
    for width in [450.0, 600.0, 320.0, 610.0, 400.0] {
        page.update_at(width + 7.0);
        page.assert_fresh_at(width, &format!("at {width}"));
    }
}

#[test]
fn a_total_is_not_kept_from_one_update_to_the_next() {
    // Given: a width change to 600 px, whose height query of the list
    // keeps a total of six rows of 20 px
    let page = column_list(6, "", 400.0);
    page.update_at(600.0);
    assert_eq!(page.rect(page.list)[3], 120.0);

    // When: a row grows 10 px as the window narrows, in one update,
    // and the window is 600 px again in the next, with no row changed:
    // a height query made from what the first one was made from
    page.set_class(page.rows[2], "row tall");
    page.update_at(500.0);
    page.update_at(600.0);

    // Then: the list is as tall as its rows are now
    assert_eq!(page.rect(page.list), [0.0, 0.0, 600.0, 130.0]);
    assert_eq!(page.rect(page.rows[5]), [0.0, 110.0, 600.0, 20.0]);
    page.assert_fresh_at(600.0, "wide, narrow with a taller row, wide");
}
