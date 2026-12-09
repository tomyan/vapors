//! Two reshaped slots whose edits put steps in at one place in the kept
//! order decline (`Places` in `order_splice_owners.rs`): which of the
//! two goes first there is not read. Each case also matches a full
//! update through the oracle. Without the check, the order of the edits
//! at that place is the order of the reshaped slots, which need not be
//! tree order.

use crate::support;

use support::layers_page::layers_page;
use support::splice_page::{assert_declined, matches_full, updated};
use vapors_dom::Dom;
use vapors_elements::SpliceDecline;

#[test]
fn notes_appended_in_a_note_and_after_it_in_its_parent_decline() {
    // Given: slot 1 holds a note, and the note holds a note of its own
    let page = layers_page(8, 3, &[]);
    page.note(page.slots[1]);
    let outer = page.note(page.slots[1]);
    let inner = page.note(outer);
    updated(&page.rows);

    // When: a note appended in the inner note and one appended after the
    // outer note in the slot: both put their steps after the inner note's
    page.note(inner);
    page.note(page.slots[1]);
    let counts = updated(&page.rows);

    // Then
    assert_declined(&counts, SpliceDecline::OwnersShareAPlace);
    matches_full(&page.rows, "two owners after the inner note");
}

#[test]
fn a_note_put_in_before_a_sibling_and_one_appended_deep_in_the_note_before_decline() {
    // Given: slot 1 holds notes M and N; M's last in-flow box is D, which
    // holds a note T
    let page = layers_page(8, 3, &[]);
    let m = page.note(page.slots[1]);
    let n = page.note(page.slots[1]);
    let d = page.note(m);
    page.note(d);
    updated(&page.rows);

    // When: F put in between M and N, before N's steps, and G appended
    // in D, after T's: both at N's place
    {
        let mut doc = page.rows.doc.borrow_mut();
        let f = doc.create_element("div");
        doc.set_attribute(f, "class", "note");
        doc.insert_before(page.slots[1], f, Some(n));
    }
    page.note(d);
    let counts = updated(&page.rows);

    // Then
    assert_declined(&counts, SpliceDecline::OwnersShareAPlace);
    matches_full(&page.rows, "two owners at the next sibling's place");
}

#[test]
fn a_note_appended_after_a_note_and_one_appended_deep_in_it_decline() {
    // Given: slot 1 holds note M; M's last in-flow box is D, which holds
    // a note T
    let page = layers_page(8, 3, &[]);
    let m = page.note(page.slots[1]);
    let d = page.note(m);
    page.note(d);
    updated(&page.rows);

    // When: G appended in D, after T's steps, and F appended after M,
    // after the last kept in-flow box of M's subtree, T (not G, which
    // has no place yet)
    page.note(d);
    page.note(page.slots[1]);
    let counts = updated(&page.rows);

    // Then
    assert_declined(&counts, SpliceDecline::OwnersShareAPlace);
    matches_full(&page.rows, "two owners after a kept subtree's last box");
}
