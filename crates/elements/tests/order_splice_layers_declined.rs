//! Positioned boxes put in or taken out that the order splice cannot
//! place exactly (`order_splice_layers.rs`) decline and walk the whole
//! tree, each with the condition that declined it (`SpliceDecline`); a
//! box that roots a stacking context declines as before. Each also
//! matches a full update through the oracle.

use crate::support;

use support::layers_page::layers_page;
use support::splice_page::{assert_declined, matches_full, updated};
use vapors_dom::Dom;
use vapors_elements::SpliceDecline;

#[test]
fn a_bar_with_no_kept_positioned_sibling_after_it_declines_as_unanchored() {
    // Given
    let page = layers_page(8, 3, &[]);

    // When: appended after the slot's kept bar, the last layer of the slot
    page.put(1, "", true);
    let counts = updated(&page.rows);

    // Then
    assert_declined(&counts, SpliceDecline::LayerUnanchored);
    matches_full(&page.rows, "bar appended");
}

#[test]
fn a_bar_before_a_kept_in_flow_sibling_declines_as_unanchored() {
    // Given: slot 1 holds a note after its kept bar
    let page = layers_page(8, 3, &[]);
    page.note(page.slots[1]);
    updated(&page.rows);

    // When: a bar between the kept bar and the note, whose subtree may hold layers
    {
        let mut doc = page.rows.doc.borrow_mut();
        let note = *doc.children(page.slots[1]).last().expect("the note");
        let bar = doc.create_element("div");
        doc.set_attribute(bar, "class", "bar");
        doc.insert_before(page.slots[1], bar, Some(note));
    }
    let counts = updated(&page.rows);

    // Then
    assert_declined(&counts, SpliceDecline::LayerUnanchored);
    matches_full(&page.rows, "bar before a note");
}

#[test]
fn an_absolute_bar_held_by_a_box_other_than_its_parent_declines_as_not_held() {
    // Given: slot 1 is static, so its bars' containing block is the plot
    let page = layers_page(8, 3, &[(1, "static")]);

    // When
    page.put(1, "", false);
    let counts = updated(&page.rows);

    // Then
    assert_declined(&counts, SpliceDecline::LayerNotHeld);
    matches_full(&page.rows, "bar under a static slot");
}

#[test]
fn a_bar_taken_out_just_before_a_kept_thumb_declines() {
    // Given: slot 1 scrolls, so its thumb paints after its last layer;
    // a bar appended there is its last layer (its put in walks)
    let page = layers_page(8, 3, &[(1, "scroller")]);
    let bar = page.put(1, "", true);
    updated(&page.rows);

    // When
    page.take(&[bar]);
    let counts = updated(&page.rows);

    // Then
    assert_declined(&counts, SpliceDecline::FreedBeforeThumb);
    matches_full(&page.rows, "last bar of a scrolling slot taken out");
}

#[test]
fn edits_of_two_owners_at_one_place_decline() {
    // Given: slot 1 holds a note, and the note holds a note of its own
    let page = layers_page(8, 3, &[]);
    page.note(page.slots[1]);
    let outer = page.note(page.slots[1]);
    let inner = page.note(outer);
    updated(&page.rows);

    // When: a note appended in the inner note and one appended after it
    // in the slot: both owners put their steps after the inner note's
    page.note(inner);
    page.note(page.slots[1]);
    let counts = updated(&page.rows);

    // Then
    assert_declined(&counts, SpliceDecline::OwnersShareAPlace);
    matches_full(&page.rows, "two owners at one place");
}

#[test]
fn bars_that_root_or_hold_a_stacking_context_decline_as_stacked() {
    let cases = [
        ("flat", SpliceDecline::InsertedStacked),
        ("fixed", SpliceDecline::InsertedStacked),
        ("scrolling", SpliceDecline::InsertedStacked),
    ];
    for (class, reason) in cases {
        // Given
        let page = layers_page(8, 3, &[]);

        // When
        page.put(1, class, false);
        let counts = updated(&page.rows);

        // Then
        assert_eq!(counts.splice_decline, Some(reason), "{class}");
        matches_full(&page.rows, class);
    }
}

#[test]
fn a_bar_holding_a_positioned_box_declines_as_stacked() {
    // Given
    let page = layers_page(8, 3, &[]);

    // When: the bar's child is positioned, so it is a layer of its own
    let bar = page.put(1, "", false);
    {
        let mut doc = page.rows.doc.borrow_mut();
        let pin = doc.create_element("div");
        doc.set_attribute(pin, "class", "pin");
        doc.insert_before(bar, pin, None);
    }
    let counts = updated(&page.rows);

    // Then
    assert_declined(&counts, SpliceDecline::InsertedStacked);
    matches_full(&page.rows, "bar holding a pin");
}

#[test]
fn a_bar_with_z_index_zero_taken_out_declines_as_freed_stacked() {
    // Given
    let page = layers_page(8, 3, &[]);
    let bar = page.put(1, "flat", false);
    updated(&page.rows);

    // When
    page.take(&[bar]);
    let counts = updated(&page.rows);

    // Then
    assert_declined(&counts, SpliceDecline::FreedStacked);
    matches_full(&page.rows, "flat bar taken out");
}

#[test]
fn properties_that_would_make_a_stacking_context_are_refused() {
    // The splice reads a box's stacking from `position` and `z-index`
    // alone (`stacking.rs`); it is exact while every other property that
    // makes a stacking context is refused. A property that starts being
    // honoured fails here, and needs its stacking read first.
    for declaration in [
        "opacity: 0.5",
        "transform: translateX(1px)",
        "filter: blur(1px)",
    ] {
        // Given
        let page = layers_page(8, 3, &[]);

        // When
        let bar = page.put(1, "", false);
        page.rows
            .doc
            .borrow_mut()
            .set_attribute(bar, "style", declaration);
        let refused = page
            .rows
            .doc
            .borrow_mut()
            .update(support::rows_page::rows_viewport())
            .is_err();

        // Then
        assert!(
            refused,
            "{declaration} was honoured: read it into `Stacking` before the order splice relies on position and z-index alone"
        );
    }
}
