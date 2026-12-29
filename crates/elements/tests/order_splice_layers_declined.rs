//! Positioned boxes put in or taken out that the order splice cannot
//! place exactly (`order_splice_layers.rs`, `order_splice_previous.rs`)
//! decline and walk the whole tree, each with the condition that
//! declined it (`SpliceDecline`); a box that roots a stacking context
//! declines as before. Each also matches a full update through the
//! oracle.

use crate::support;

use support::layers_page::layers_page;
use support::splice_page::{SPLICED, assert_declined, matches_full, order, updated};
use vapors_dom::Dom;
use vapors_elements::SpliceDecline;

#[test]
fn bars_put_in_last_with_the_second_scrolling_decline_as_stacked() {
    // Given
    let page = layers_page(8, 3, &[]);

    // When: the first bar is placed after the kept bar
    // (`order_splice_previous.rs`), then the second is read
    page.put(1, "", true);
    page.put(1, "scrolling", true);
    let counts = updated(&page.rows);

    // Then
    assert_declined(&counts, SpliceDecline::InsertedStacked);
    matches_full(&page.rows, "two bars appended, the second scrolling");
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
fn a_bar_taken_out_just_before_a_kept_thumb_is_spliced_with_the_thumb_put_back() {
    // Given: slot 1 scrolls, so its thumb paints after its last layer;
    // a bar appended there is its last layer
    let page = layers_page(8, 3, &[(1, "scroller")]);
    let bar = page.put(1, "", true);
    updated(&page.rows);

    // When
    page.take(&[bar]);
    let counts = updated(&page.rows);

    // Then: the thumb goes back after the last bar left
    // (`kept_order_thumbs.rs`)
    assert_eq!(order(&counts), SPLICED);
    matches_full(&page.rows, "last bar of a scrolling slot taken out");
}

#[test]
fn bars_that_root_a_stacking_context_or_scroll_decline_as_stacked() {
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
