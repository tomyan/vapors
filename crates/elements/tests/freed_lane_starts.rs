//! Removals that build a keyed list again, dropping its lane with freed
//! rows in it: after each step the page shows the rows, tops and focus a
//! page built fresh shows, kept rows keep their nodes, removed ones are
//! stale, and the last step matches a full update.

use crate::support;

use support::freed_lane_page::{Step, run};

#[test]
fn a_full_clear_a_drain_and_a_refill_show_what_a_fresh_page_shows() {
    let steps = [
        Step::Items(vec![], true),
        Step::Drain,
        Step::Items((0..300).collect(), true),
    ];

    run((0..300).collect(), &steps);
}

#[test]
fn mixed_removals_of_runs_single_rows_and_both_ends_show_what_a_fresh_page_shows() {
    // Given: a middle run, every other row, then the first and the last
    let steps = [
        Step::Items((0..10).chain(20..40).collect(), true),
        Step::Items(
            (0..40)
                .filter(|k| k % 2 == 0 && !(10..20).contains(k))
                .collect(),
            true,
        ),
        Step::Items(
            (2..38)
                .filter(|k| k % 2 == 0 && !(10..20).contains(k))
                .collect(),
            true,
        ),
    ];

    run((0..40).collect(), &steps);
}

#[test]
fn rows_inserted_in_the_update_that_frees_others_show_what_a_fresh_page_shows() {
    // Given: removals and inserts in one update, then inserts in the
    // update after, when the slots the first freed may be taken again
    let steps = [
        Step::Items((0..5).chain(100..110).chain(15..30).collect(), true),
        Step::Items((200..215).chain(0..5).collect(), true),
    ];

    run((0..30).collect(), &steps);
}

#[test]
fn surviving_rows_moved_among_removals_and_inserts_show_what_a_fresh_page_shows() {
    let steps = [
        Step::Items(vec![9, 0, 1, 100, 3, 4, 101, 6, 8], true),
        Step::Items(vec![8, 6, 101, 4, 3, 100, 1, 0, 9, 7], true),
        Step::Items(vec![7, 9], true),
    ];

    run((0..10).collect(), &steps);
}

#[test]
fn removed_rows_remounted_before_and_after_a_drain_show_what_a_fresh_page_shows() {
    let steps = [
        Step::Items((0..5).collect(), true),
        Step::Items((0..20).collect(), true),
        Step::Drain,
        Step::Items((10..20).collect(), true),
        Step::Items((0..20).collect(), true),
    ];

    run((0..20).collect(), &steps);
}

#[test]
fn removing_rows_around_the_focused_one_keeps_focus_and_removing_it_drops_focus() {
    let steps = [
        Step::Focus(15),
        Step::Items((0..10).chain(15..20).collect(), true),
        Step::Items((0..10).collect(), true),
    ];

    let shown = run((0..20).collect(), &steps);

    let focus: Vec<_> = shown
        .iter()
        .map(support::freed_lane_page::Shown::focus)
        .collect();
    assert_eq!(focus, [Some(15), Some(15), None]);
}

#[test]
fn a_removal_reversed_before_any_update_shows_what_a_fresh_page_shows() {
    let steps = [
        Step::Items(vec![], false),
        Step::Items((0..30).collect(), true),
        Step::Items((0..5).collect(), false),
        Step::Items((0..30).collect(), true),
    ];

    run((0..30).collect(), &steps);
}
