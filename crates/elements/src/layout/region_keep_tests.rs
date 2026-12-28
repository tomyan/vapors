//! A region root's members built once per update (E559 P2, E606-W7):
//! the guard's member build serves the root's first ask, and the nested
//! tree a size query lays out, with its Taffy caches, serves the final
//! layout that follows, as the boxes of a kept subtree would; both are
//! released at the final layout, or at the end of the layout unasked.
//! Every page is as with regions off.

use std::cell::RefCell;
use std::rc::Rc;

use vapors_compiler_examples::region_message_card::{RegionMessageCard, RegionMessageCardProps};
use vapors_compiler_examples::region_order_row::{RegionOrderRow, RegionOrderRowProps};
use vapors_text::FontSystem;

use super::nested::NestedCounts;
use crate::document::Document;
use crate::layout::lane_page::{VIEWPORT, element};
use crate::layout::region::parity::assert_as_off;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "a region root's members are built once an update: the guard's build serves the first ask, \
    the size query's nested tree the final layout (layout/region_nested_keep.rs); reproduce: \
    cargo nextest run -p vapors-elements layout::region::keep";

/// The evaluator's counts laying out `rows` instances of `template`
/// with regions on and record reuse off, so each row is evaluated.
fn counted(template: &str, rows: usize) -> NestedCounts {
    let doc = Rc::new(RefCell::new(Document::new(FontSystem::bundle_only())));
    doc.borrow_mut().boxes.regions_off = false;
    doc.borrow_mut().boxes.region_reuse_off = true;
    let body = doc.borrow().body();
    let _kept: Vec<Box<dyn std::any::Any>> = (0..rows)
        .map(|_| -> Box<dyn std::any::Any> {
            match template {
                "orders" => Box::new(RegionOrderRow::mount(
                    &doc,
                    body,
                    RegionOrderRowProps::default(),
                )),
                _ => Box::new(RegionMessageCard::mount(
                    &doc,
                    body,
                    RegionMessageCardProps::default(),
                )),
            }
        })
        .collect();
    doc.borrow_mut().update(VIEWPORT).expect("updates");
    doc.borrow().boxes.region_counts
}

#[test]
fn a_message_card_is_built_once_for_its_size_query_and_final_layout() {
    // Given / When: message-text, a flex: 1 item, is asked twice
    let counts = counted("messages", 1);

    // Then: the guard's build serves both asks
    assert_eq!(counts.evaluations, 2, "{FIX}");
    assert_eq!(
        counts.member_builds, 0,
        "the evaluator built members again; {FIX}"
    );
    assert_eq!(counts.guard_builds_used, 1, "{FIX}");
    assert_eq!(
        counts.kept_dropped_unasked, 0,
        "released at the final layout; {FIX}"
    );
}

#[test]
fn order_rows_hold_each_root_until_its_final_layout() {
    // Given / When: 3 rows, c-number, c-customer and c-status asked
    // twice, c-amount once
    let counts = counted("orders", 3);

    // Then: the first row's four roots are served by the guard's
    // builds; the two rows after repeat them, hold no guard build
    // (`region_repeat.rs`), and are built once each at their first ask
    assert_eq!(counts.evaluations, 21, "{counts:?}; {FIX}");
    assert_eq!(
        (counts.repeats, counts.member_builds),
        (8, 8),
        "a root's members are built once: {counts:?}; {FIX}"
    );
    assert_eq!(counts.guard_builds_used, 4, "{FIX}");
    assert_eq!(
        counts.held_roots_peak, 4,
        "every guard build held at the layout's start; {FIX}"
    );
    assert!(counts.held_bytes_peak > 0, "{FIX}");
    assert_eq!(counts.kept_dropped_unasked, 0, "{FIX}");
}

/// Cards each in a 120px flex row, `flex: 1 1 auto`: measured at their
/// max-content width, then laid out narrower, their lines wrapping.
fn shrunk_cards(on: bool, cards: usize) -> Document {
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    for _ in 0..cards {
        let row = element(&mut doc, body, "row", None);
        let card = element(&mut doc, row, "card", None);
        doc.arena
            .get_mut(card, "hint")
            .element_mut()
            .expect("an element")
            .region_hint = true;
        element(
            &mut doc,
            card,
            "line",
            Some("Ada Lovelace wrote the first program"),
        );
    }
    let css = "body { margin: 0 } .row { display: flex; width: 120px } .card { flex: 1 1 auto; padding: 4px }";
    doc.add_stylesheet("page.css", css).expect("parses");
    doc.boxes.regions_off = !on;
    doc.update(VIEWPORT).expect("updates");
    doc
}

#[test]
fn a_card_measured_wider_than_it_is_laid_out_lays_out_as_with_regions_off() {
    // Given / When
    let (off, on) = (shrunk_cards(false, 1), shrunk_cards(true, 1));

    // Then: flex asks the card 4 ways; the kept tree answers each, the
    // narrower final layout afresh
    assert_as_off(&off, &on, FIX);
    let counts = on.boxes.region_counts;
    assert_eq!((counts.evaluations, counts.member_builds), (4, 0), "{FIX}");
}

#[test]
fn a_copied_card_that_repeats_the_first_holds_no_guard_build_to_drop() {
    // Given / When: the second card repeats the first (`region_repeat.rs`)
    // and takes its record (reuse on)
    let (off, on) = (shrunk_cards(false, 2), shrunk_cards(true, 2));

    // Then: a copied root that is no repeat drops its build when its
    // copy is noted (`region_repeat_tests.rs`, the root with another
    // attribute)
    assert_as_off(&off, &on, FIX);
    let counts = on.boxes.region_counts;
    assert_eq!(counts.copies, 1, "{FIX}");
    assert_eq!((counts.repeats, counts.dropped_at_copy), (1, 0), "{FIX}");
    assert_eq!(
        counts.kept_dropped_unasked, 0,
        "dropped when copied, not at the end; {FIX}"
    );
}

#[test]
fn nested_trees_make_no_alike_lookups() {
    // Given / When: a nested tree holds one region's members, so a
    // lookup there rarely finds anything (E606-R13)
    let (messages, orders) = (counted("messages", 1), counted("orders", 3));

    // Then
    assert_eq!(
        messages.nested_lookups, 0,
        "a nested tree looked a subtree up; {FIX}"
    );
    assert_eq!(
        orders.nested_lookups, 0,
        "a nested tree looked a subtree up; {FIX}"
    );
}
