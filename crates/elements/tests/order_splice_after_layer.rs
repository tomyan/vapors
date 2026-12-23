//! Positioned boxes with `z-index: auto` put in with no kept layer
//! sibling after them are spliced in just after the layer before them
//! within their parent (`order_splice_previous.rs`): a kept auto-layer
//! sibling with nothing stacked below it, or the parent itself when it
//! is an auto layer or roots a context. Each case is spliced with its
//! damage known, and matches a full update through the oracle (scene,
//! clips and hits); a debug build also compares the spliced order with
//! one walked afresh (`kept_order_check.rs`) and holds the damage to the
//! scenes before and after (`damage_check.rs`).

use crate::support;

use support::after_layer_page::{AfterLayerPage, after_layer_page};
use support::splice_page::{SPLICED, matches_full, order, updated};
use vapors_elements::UpdateCounts;

/// `counts` show a splice, no decline, and damage known as rects.
fn assert_spliced(counts: &UpdateCounts, context: &str) {
    assert_eq!(
        (order(counts), counts.splice_decline, counts.damage_decline),
        (SPLICED, None, None),
        "{context}"
    );
    assert!(counts.damage_rects > 0, "{context}: no damage rects");
}

/// Updates `page`, then holds the update to a splice and a full update.
fn spliced(page: &AfterLayerPage, context: &str) {
    let counts = updated(&page.rows);
    assert_spliced(&counts, context);
    matches_full(&page.rows, context);
}

#[test]
fn cells_put_into_an_empty_positioned_box_are_spliced_after_it() {
    // Given: the compact-row shape, an auto layer with no children
    let page = after_layer_page(&["", ""], "");

    // When
    page.cells(0, 2, "");

    // Then
    spliced(&page, "cells into an empty owner");
}

#[test]
fn a_cell_appended_after_a_kept_cell_is_spliced_after_that_cell() {
    // Given
    let page = after_layer_page(&[""], "");
    page.cells(0, 1, "");
    updated(&page.rows);

    // When
    page.cells(0, 1, "abs");

    // Then
    spliced(&page, "cell after a kept cell");
}

#[test]
fn a_cell_appended_after_kept_in_flow_notes_is_spliced_after_the_owner() {
    // Given
    let page = after_layer_page(&[""], "");
    page.add(page.owners[0], "note");
    let last = page.add(page.owners[0], "note");
    page.add(last, "note");
    updated(&page.rows);

    // When
    page.cells(0, 1, "");

    // Then
    spliced(&page, "cell after notes");
}

#[test]
fn a_cell_before_a_kept_note_holding_a_layer_is_spliced_before_that_layer() {
    // Given: the next kept child is in flow and holds a pin, a layer
    let page = after_layer_page(&[""], "");
    let note = page.add(page.owners[0], "note");
    page.add(note, "pin");
    updated(&page.rows);

    // When
    page.cell_before(note, "");

    // Then
    spliced(&page, "cell before a note holding a pin");
}

#[test]
fn cells_put_into_an_owner_that_roots_a_context_are_spliced_after_its_frame() {
    for class in ["raised", "flat", "sunk"] {
        // Given
        let page = after_layer_page(&[class, ""], "");
        page.add(page.owners[0], "note");
        updated(&page.rows);

        // When
        page.cells(0, 2, "");

        // Then
        spliced(&page, class);
    }
}

#[test]
fn cells_put_into_a_scrolling_owner_that_roots_a_context_go_before_its_thumb() {
    // Given: the owner's thumb step is the one just after its frame,
    // where the cells go, so it is not inside the run they follow
    let page = after_layer_page(&["raised scrolls", ""], "");
    page.add(page.owners[0], "note");
    updated(&page.rows);

    // When
    page.cells(0, 2, "");

    // Then
    spliced(&page, "raised scroller");
}

#[test]
fn a_cell_holding_a_positioned_child_is_spliced_with_both_runs() {
    // Given
    let page = after_layer_page(&[""], "");

    // When
    let cell = page.cells(0, 1, "")[0];
    page.add(cell, "pin");

    // Then
    spliced(&page, "cell holding a pin");
}

#[test]
fn cells_under_an_owner_followed_by_another_in_a_scroller_are_spliced() {
    // Given: the scroller's thumb follows the second owner's run
    let page = after_layer_page(&["", ""], "scroller");

    // When
    page.cells(0, 2, "");

    // Then
    spliced(&page, "first owner in a scroller");
}

#[test]
fn cells_put_into_two_owners_in_one_update_are_spliced() {
    // Given
    let page = after_layer_page(&["", "", ""], "");

    // When
    page.cells(0, 2, "");
    page.cells(2, 3, "");

    // Then
    spliced(&page, "two owners");
}

#[test]
fn a_cell_appended_as_a_kept_cell_s_later_siblings_are_freed_is_spliced() {
    // Given: a kept cell, then a freed cell and a freed note after it
    let page = after_layer_page(&[""], "");
    page.cells(0, 1, "");
    let gone = [page.cells(0, 1, "abs")[0], page.add(page.owners[0], "note")];
    updated(&page.rows);

    // When
    page.take(&gone);
    page.cells(0, 1, "");

    // Then
    spliced(&page, "cell appended as others are freed");
}

#[test]
fn cells_put_in_and_taken_out_repeatedly_are_spliced_each_time() {
    // Given
    let page = after_layer_page(&["", ""], "");

    for round in 0..3 {
        // When
        let cells = page.cells(0, 3, "");
        spliced(&page, &format!("round {round}: cells in"));
        page.take(&cells);
        let off = updated(&page.rows);

        // Then
        assert_eq!(order(&off), SPLICED, "round {round}: cells out");
        matches_full(&page.rows, &format!("round {round}: cells out"));
    }
}
