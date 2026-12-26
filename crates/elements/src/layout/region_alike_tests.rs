//! Regions in alike subtrees (E559 P2, found by the E606 probe's
//! equivalence gate): within one layout a subtree equal to an earlier one
//! takes the earlier one's cached answers (`alike.rs`), so a region root
//! inside it was never evaluated and had no record, and paint refused it.
//! Two identical message cards, the smallest page that failed: each card's
//! region stands with its own record, and the page is as with regions off.

use std::cell::RefCell;
use std::rc::Rc;

use vapors_compiler_examples::region_message_card::{RegionMessageCard, RegionMessageCardProps};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::layout::lane_page::VIEWPORT;
use crate::layout::region::parity::assert_as_off;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "a region root in a subtree alike to an earlier one must be evaluated and recorded (layout/alike.rs); \
    reproduce: cargo nextest run -p vapors-elements layout::region::alike";

/// Two message cards under body, laid out with regions `on`, lanes `lanes`.
fn two_cards(on: bool, lanes: bool) -> (Rc<RefCell<Document>>, Vec<Box<dyn std::any::Any>>) {
    let doc = Rc::new(RefCell::new(Document::new(FontSystem::bundle_only())));
    doc.borrow_mut().boxes.regions_off = !on;
    doc.borrow_mut().boxes.lanes_off = !lanes;
    let body = doc.borrow().body();
    let cards = (0..2)
        .map(|_| -> Box<dyn std::any::Any> {
            Box::new(RegionMessageCard::mount(
                &doc,
                body,
                RegionMessageCardProps::default(),
            ))
        })
        .collect();
    doc.borrow_mut().update(VIEWPORT).expect("updates");
    (doc, cards)
}

#[test]
fn each_of_two_identical_cards_keeps_its_own_record() {
    for lanes in [false, true] {
        // Given / When
        let (off, _off_cards) = two_cards(false, lanes);
        let (on, _on_cards) = two_cards(true, lanes);

        // Then
        let (off, on) = (off.borrow(), on.borrow());
        assert_eq!(
            on.boxes.regions.records().count(),
            2,
            "lanes {lanes}; {FIX}"
        );
        assert_as_off(&off, &on, &format!("lanes {lanes}; {FIX}"));
    }
}
