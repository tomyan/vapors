//! A row left unpainted while visible, hidden in the same update that
//! scrolls it near: it is painted again and `visibility: hidden`, so it
//! must leave `Painted.visible`. Each assertion holds in a build
//! without debug assertions, where the update's own kept-paint check
//! does not run.

use vapors_dom::{Dom, NodeId};

use crate::paint_skip_page::{Page, shown};

/// Rows down the list to scroll so `shown[40]` is near: 40 shown rows
/// and 163 kept ones sit above it (`paint_skip_page.rs` `insert`).
const NEAR_40: f32 = 203.0;

const FIX: &str = "a box an earlier paint left unpainted and that is painted again hidden must \
    leave Painted.visible as a fresh paint leaves it (paint_skip.rs revealed, paint_own.rs); \
    reproduce: cargo nextest run -p vapors-elements paint_skip::hide_near";

/// The slot of `node`'s box in the last update.
fn slot_of(page: &Page, node: NodeId) -> usize {
    page.doc.boxes.slot_of(node).expect("the row has a box")
}

/// The ids `visible` holds, in order.
fn visible(page: &Page) -> Vec<NodeId> {
    let mut ids: Vec<NodeId> = page.last().visible.iter().copied().collect();
    ids.sort_unstable_by_key(|id| format!("{id:?}"));
    ids
}

#[test]
fn a_far_row_left_unpainted_then_hidden_and_scrolled_near_in_one_update_is_not_visible() {
    // Given: the row unpainted and visible
    let mut page = shown("row");
    let row = page.shown[40];
    let unpainted = crate::paint_skip_check::exactly(page.last()).expect("rows left unpainted");
    assert!(
        unpainted.contains_key(&slot_of(&page, row)),
        "the row starts unpainted"
    );
    assert!(page.last().is_visible(row), "and visible");

    // When: one update hides it and brings it near
    page.doc.set_attribute(row, "class", "row hidden");
    page.scroll_to_row(NEAR_40);
    let painted = page.painted();

    // Then: painted now, and hidden
    let unpainted = crate::paint_skip_check::exactly(page.last());
    let still = unpainted.is_some_and(|slots| slots.contains_key(&slot_of(&page, row)));
    assert!(
        painted > 0 && !still,
        "the row is near and painted: {painted} boxes, still unpainted {still}"
    );
    assert!(
        !page.last().is_visible(row),
        "the hidden row is not visible\n{FIX}"
    );
}

#[test]
fn a_far_row_hidden_and_scrolled_near_in_one_update_holds_the_visible_ids_of_two_updates() {
    // Given: the same change in one update, and in two
    let mut once = shown("row");
    let mut twice = shown("row");
    let row = once.shown[40];

    // When
    once.doc.set_attribute(row, "class", "row hidden");
    once.scroll_to_row(NEAR_40);
    once.painted();
    twice.scroll_to_row(NEAR_40);
    twice.painted();
    twice.doc.set_attribute(row, "class", "row hidden");
    twice.painted();

    // Then
    assert_eq!(visible(&once), visible(&twice), "the visible ids\n{FIX}");
}
