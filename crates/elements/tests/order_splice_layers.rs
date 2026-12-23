//! Positioned boxes with `z-index: auto` put in or taken out under
//! several slots in one update, as gui-bench's chart bars are, are
//! spliced into or out of the kept paint order in place of walking the
//! whole tree (`order_splice_layers.rs`). Each case matches a full update
//! through the oracle, and a debug build compares every spliced order
//! with one walked afresh (`kept_order_check.rs`): together a
//! differential test of the spliced order against a fresh walk.

use crate::support;

use vapors_dom::Dom;

use support::layers_page::{LayersPage, layers_page};
use support::splice_page::{SPLICED, inserted, many_rows, matches_full, order, updated};

const SLOTS: usize = 6;

fn page() -> LayersPage {
    layers_page(8, SLOTS, &[])
}

#[test]
fn bars_put_in_under_several_slots_in_one_update_are_spliced() {
    // Given
    let page = page();

    // When: a bar before each slot's kept bar
    page.put_in_each(&[0, 2, 3, 5], "");
    let counts = updated(&page.rows);

    // Then: one splice, no walk
    assert_eq!(order(&counts), SPLICED);
    assert_eq!(counts.parts_visited_kept, 0, "of {counts:#?}");
    matches_full(&page.rows, "bars put in under four slots");
}

#[test]
fn bars_taken_out_of_several_slots_in_one_update_are_spliced() {
    // Given
    let page = page();
    let bars = page.put_in_each(&[0, 1, 4], "");
    updated(&page.rows);

    // When
    page.take(&bars);
    let counts = updated(&page.rows);

    // Then
    assert_eq!(order(&counts), SPLICED);
    matches_full(&page.rows, "bars taken out of three slots");
}

#[test]
fn bars_put_in_and_taken_out_repeatedly_are_spliced_each_time() {
    // Given
    let page = page();
    let every: Vec<usize> = (0..SLOTS).collect();

    for round in 0..3 {
        // When
        let bars = page.put_in_each(&every, "");
        let on = updated(&page.rows);
        matches_full(&page.rows, &format!("round {round}: bars on"));
        page.take(&bars);
        let off = updated(&page.rows);

        // Then
        assert_eq!(
            (order(&on), order(&off)),
            (SPLICED, SPLICED),
            "round {round}"
        );
        matches_full(&page.rows, &format!("round {round}: bars off"));
    }
}

#[test]
fn bars_with_in_flow_children_and_in_flow_siblings_are_spliced() {
    // Given: slot 4 holds an in-flow note after its kept bar
    let page = page();
    page.note(page.slots[4]);
    updated(&page.rows);

    // When: a bar with an in-flow child in slot 1, a bar and a second
    // note together in slot 4, and a row put in under the body
    let bar = page.put(1, "", false);
    page.note(bar);
    page.put(4, "", false);
    page.note(page.slots[4]);
    inserted(&page.rows, Some(3), "");
    let counts = updated(&page.rows);

    // Then
    assert_eq!(order(&counts), SPLICED);
    matches_full(&page.rows, "bars and in-flow boxes put in together");
}

#[test]
fn bars_interleaved_with_kept_bars_are_spliced_between_them() {
    // Given: slot 0 holds three kept bars
    let page = page();
    let kept: Vec<_> = (0..2).map(|_| page.put(0, "kept", true)).collect();
    updated(&page.rows);

    // When: a bar before the first kept bar and one between the others
    page.put(0, "", false);
    {
        let mut doc = page.rows.doc.borrow_mut();
        let bar = doc.create_element("div");
        doc.set_attribute(bar, "class", "bar");
        doc.insert_before(page.slots[0], bar, Some(kept[1]));
    }
    let counts = updated(&page.rows);

    // Then
    assert_eq!(order(&counts), SPLICED);
    matches_full(&page.rows, "bars between kept bars");
}

#[test]
fn relatively_positioned_bars_are_spliced() {
    // Given
    let page = page();

    // When
    let bars = page.put_in_each(&[1, 3], "relative");
    let on = updated(&page.rows);
    matches_full(&page.rows, "relative bars put in");
    page.take(&bars);
    let off = updated(&page.rows);

    // Then
    assert_eq!((order(&on), order(&off)), (SPLICED, SPLICED));
    matches_full(&page.rows, "relative bars taken out");
}

#[test]
fn bars_over_many_rows_are_spliced_without_visiting_the_rows() {
    // Given
    let page = layers_page(many_rows(), 24, &[]);
    let every: Vec<usize> = (0..24).collect();

    // When
    let bars = page.put_in_each(&every, "");
    let on = updated(&page.rows);
    page.take(&bars);
    let off = updated(&page.rows);

    // Then
    assert_eq!((order(&on), order(&off)), (SPLICED, SPLICED));
    assert_eq!((on.parts_visited_kept, off.parts_visited_kept), (0, 0));
    matches_full(&page.rows, "24 bars over many rows, off");
}

#[test]
fn seeded_sequences_of_bar_changes_match_a_full_update() {
    // Given: a fixed linear congruential sequence, so a failure reproduces
    let page = page();
    let mut held: Vec<Option<vapors_dom::NodeId>> = vec![None; SLOTS];
    let mut seed: u64 = 0x5eed_0321;
    let mut next = move || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) as usize
    };

    for step in 0..24 {
        // When: each slot's bar toggled with probability one half
        for (slot, bar) in held.iter_mut().enumerate() {
            if next() % 2 == 0 {
                continue;
            }
            match bar.take() {
                Some(node) => page.take(&[node]),
                None => *bar = Some(page.put(slot, "", false)),
            }
        }
        let counts = updated(&page.rows);

        // Then
        assert_eq!(order(&counts).0, 0, "step {step} walked: {counts:#?}");
        matches_full(&page.rows, &format!("seeded step {step}"));
    }
}

#[test]
fn a_bar_holding_a_positioned_box_is_spliced() {
    // Given
    let page = layers_page(8, 3, &[]);

    // When: the bar's child is positioned, a layer of the same context
    // after the bar's own run
    let bar = page.put(1, "", false);
    {
        let mut doc = page.rows.doc.borrow_mut();
        let pin = doc.create_element("div");
        doc.set_attribute(pin, "class", "pin");
        doc.insert_before(bar, pin, None);
    }
    let counts = updated(&page.rows);

    // Then
    assert_eq!(order(&counts), SPLICED, "{:?}", counts.splice_decline);
    matches_full(&page.rows, "bar holding a pin");
}

#[test]
fn a_bar_appended_after_the_slot_s_kept_bar_is_spliced_after_it() {
    // Given
    let page = layers_page(8, 3, &[]);

    // When: no kept layer follows it; the kept bar before it is the
    // previous layer (`order_splice_previous.rs`)
    page.put(1, "", true);
    let counts = updated(&page.rows);

    // Then
    assert_eq!((order(&counts), counts.splice_decline), (SPLICED, None));
    matches_full(&page.rows, "bar appended");
}

#[test]
fn a_bar_before_a_kept_in_flow_sibling_is_spliced_after_the_kept_bar() {
    // Given: slot 1 holds a note after its kept bar
    let page = layers_page(8, 3, &[]);
    page.note(page.slots[1]);
    updated(&page.rows);

    // When
    {
        let mut doc = page.rows.doc.borrow_mut();
        let note = *doc.children(page.slots[1]).last().expect("the note");
        let bar = doc.create_element("div");
        doc.set_attribute(bar, "class", "bar");
        doc.insert_before(page.slots[1], bar, Some(note));
    }
    let counts = updated(&page.rows);

    // Then
    assert_eq!((order(&counts), counts.splice_decline), (SPLICED, None));
    matches_full(&page.rows, "bar before a note");
}
