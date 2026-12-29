//! Positioned boxes put in with no kept layer sibling after them that
//! the splice cannot place after a previous layer
//! (`order_splice_previous.rs`) still decline and walk the whole tree,
//! reported as `LayerUnanchored` (the conditions are told apart in that
//! module's unit tests), or for the reason another check names. Each
//! also matches a full update through the oracle.

use crate::support;

use support::after_layer_page::{AfterLayerPage, after_layer_page};
use support::splice_page::{SPLICED, assert_declined, matches_full, order, updated};
use vapors_elements::SpliceDecline;

/// Updates `page` and holds the update to a walk for `reason` and to a
/// full update.
fn declined(page: &AfterLayerPage, reason: SpliceDecline, context: &str) {
    let counts = updated(&page.rows);
    assert_declined(&counts, reason);
    matches_full(&page.rows, context);
}

/// A page with one owner holding a kept cell with `class`, and under it
/// a child with `below`, if any.
fn kept_cell(class: &str, below: &[&str]) -> AfterLayerPage {
    let page = after_layer_page(&[""], "");
    let mut parent = page.cells(0, 1, class)[0];
    for class in below {
        parent = page.add(parent, class);
    }
    updated(&page.rows);
    page
}

#[test]
fn cells_put_into_an_in_flow_owner_decline_as_unanchored() {
    // Given
    let page = after_layer_page(&["static"], "");

    // When
    page.cells(0, 2, "");

    // Then
    declined(&page, SpliceDecline::LayerUnanchored, "static owner");
}

#[test]
fn a_cell_after_a_kept_sibling_holding_something_stacked_declines_as_unanchored() {
    let cases: [(&str, &str, &[&str]); 4] = [
        ("a pin below", "", &["pin"]),
        (
            "a pin under a static scroller",
            "",
            &["cell scrolls", "pin"],
        ),
        ("a sibling rooting a context", "raised", &[]),
        ("an in-flow scroller", "scrolls", &[]),
    ];
    for (context, class, below) in cases {
        // Given
        let page = kept_cell(class, below);

        // When
        page.cells(0, 1, "");

        // Then
        declined(&page, SpliceDecline::LayerUnanchored, context);
    }
}

#[test]
fn a_cell_after_a_kept_cell_given_a_note_in_the_same_update_declines_as_sharing_a_place() {
    // Given
    let page = kept_cell("", &[]);
    let kept = page.rows.doc.borrow().children(page.owners[0])[0];

    // When: the note's outline and the new cell go just after the kept cell
    page.add(kept, "note");
    page.cells(0, 1, "");

    // Then
    declined(&page, SpliceDecline::OwnersShareAPlace, "note and cell");
}

#[test]
fn cells_put_into_the_last_owner_inside_a_scroller_are_spliced_with_the_thumb_moved() {
    // Given: the scroller's thumb follows the owner's box
    let page = after_layer_page(&[""], "scroller");

    // When
    page.cells(0, 2, "");

    // Then: the thumb moves after the last cell (`kept_order_thumbs.rs`)
    let counts = updated(&page.rows);
    assert_eq!(order(&counts), SPLICED);
    matches_full(&page.rows, "last owner in a scroller");
}

#[test]
fn a_cell_before_a_kept_scroller_in_an_owner_rooting_a_context_declines_as_unanchored() {
    // Given: the scroller's thumb lies in the owner's frame
    let page = after_layer_page(&["raised"], "");
    let scroller = page.add(page.owners[0], "cell scrolls");
    updated(&page.rows);

    // When
    page.cell_before(scroller, "");

    // Then
    declined(
        &page,
        SpliceDecline::LayerUnanchored,
        "scroller in a context",
    );
}
