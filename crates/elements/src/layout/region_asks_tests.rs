//! Which callers ask the region evaluator more than once (E606-W3): one
//! order row and one message card, regions on, each evaluation's root
//! and inputs noted. Taffy answers a final layout only from its final
//! layout entry (taffy 0.15.1 `tree/cache.rs` `get`), so a root sized
//! by its parent first (a size query) is evaluated twice.

use std::cell::RefCell;
use std::rc::Rc;

use taffy::RunMode;
use vapors_compiler_examples::region_message_card::{RegionMessageCard, RegionMessageCardProps};
use vapors_compiler_examples::region_order_row::{RegionOrderRow, RegionOrderRowProps};
use vapors_text::FontSystem;

use super::nested::{take_asks, trace_asks};
use crate::document::Document;
use crate::layout::lane_page::VIEWPORT;

/// Each evaluation of one `template` instance: the root's class, its
/// run mode and what it was given.
fn asks(template: &str) -> Vec<String> {
    let doc = Rc::new(RefCell::new(Document::new(FontSystem::bundle_only())));
    doc.borrow_mut().boxes.regions_on = true;
    // the debug build's fresh layout evaluates each root again; only
    // the update's own asks are traced
    doc.borrow_mut().skip_layout_check();
    let body = doc.borrow().body();
    let _kept: Box<dyn std::any::Any> = match template {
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
    };
    trace_asks();
    doc.borrow_mut().update(VIEWPORT).expect("updates");
    let doc = doc.borrow();
    take_asks()
        .into_iter()
        .map(|(root, input)| {
            let class = doc.attribute(root, "class").unwrap_or_default();
            format!(
                "{class}: {:?} known {:?} available {:?} sizing {:?}",
                input.run_mode, input.known_dimensions, input.available_space, input.sizing_mode
            )
        })
        .collect()
}

fn modes(asks: &[String]) -> (usize, usize) {
    let layouts = asks
        .iter()
        .filter(|a| a.contains(&format!("{:?}", RunMode::PerformLayout)))
        .count();
    (asks.len() - layouts, layouts)
}

#[test]
fn an_order_row_asks_one_root_twice() {
    // Given / When
    let asks = asks("orders");

    // Then: 2 roots, 3 evaluations: c-number, absolute with no width, is
    // measured and then laid out; c-amount, 120px wide, laid out once
    assert_eq!(modes(&asks), (1, 2), "{asks:#?}");
    assert!(
        asks[0].starts_with("cell c-number: ComputeSize"),
        "{asks:#?}"
    );
    assert!(
        asks[1].starts_with("cell c-number: PerformLayout"),
        "{asks:#?}"
    );
    assert!(
        asks[2].starts_with("cell c-amount: PerformLayout"),
        "{asks:#?}"
    );
}

#[test]
fn a_message_card_asks_its_root_twice() {
    // Given / When
    let asks = asks("messages");

    // Then: 1 root, 2 evaluations: message-text, a flex: 1 item, asked
    // its height at its width, then laid out at both
    assert_eq!(modes(&asks), (1, 1), "{asks:#?}");
    assert!(
        asks[0].starts_with("message-text: ComputeSize"),
        "{asks:#?}"
    );
    assert!(
        asks[1].starts_with("message-text: PerformLayout"),
        "{asks:#?}"
    );
}
