//! The drain after each frame drops all that is held, and counts it.

use std::cell::RefCell;
use std::time::Duration;

use vapors_dom::Dom;
use vapors_elements::Document;
use vapors_signals::{Owner, Signal, held_count, hold_disposed};
use vapors_text::FontSystem;

/// Disposes, when dropped, an owner holding the next link, `left` more.
struct Chain {
    left: usize,
}

impl Drop for Chain {
    fn drop(&mut self) {
        if self.left > 0 {
            let owner = Owner::new();
            let next = Chain {
                left: self.left - 1,
            };
            owner.with(|| {
                let _signal = Signal::new(std::rc::Rc::new(next));
            });
            owner.dispose();
        }
    }
}

/// A held disposal starting a chain of `links` more.
fn held_chain(links: usize) {
    hold_disposed(true);
    let owner = Owner::new();
    owner.with(|| {
        let _signal = Signal::new(std::rc::Rc::new(Chain { left: links }));
    });
    owner.dispose();
}
use super::{drain_held, drain_line};
use crate::run::Drained;

#[test]
fn the_drain_drops_every_held_node_and_disposal_and_counts_them() {
    // Given: a group of two freed and one disposal, held
    let document = RefCell::new(Document::new(FontSystem::bundle_only()));
    document.borrow_mut().hold_freed(true);
    hold_disposed(true);
    let group = {
        let mut doc = document.borrow_mut();
        let group = doc.create_element("div");
        let child = doc.create_element("div");
        doc.append(group, child);
        let body = doc.body();
        doc.append(body, group);
        group
    };
    let owner = Owner::new();
    owner.with(|| {
        let _signal = Signal::new(1);
    });
    owner.dispose();
    document.borrow_mut().remove(group);

    // When
    let drained = drain_held(&document);

    // Then
    assert_eq!(drained.items, 3, "two nodes and one disposal");
    assert_eq!((document.borrow().held_count(), held_count()), (0, 0));
    hold_disposed(false);
}

#[test]
fn a_drain_with_nothing_held_counts_nothing() {
    // Given
    let document = RefCell::new(Document::new(FontSystem::bundle_only()));

    // When
    let drained = drain_held(&document);

    // Then
    assert_eq!(drained.items, 0);
}

#[test]
fn the_drain_line_gives_the_median_and_largest_items_and_time() {
    // Given
    let drained = [(0, 3), (40, 900), (20, 400)].map(|(items, micros)| Drained {
        items,
        took: Duration::from_micros(micros),
    });

    // When
    let line = drain_line(&drained);

    // Then
    assert_eq!(
        line,
        "drain after the frame (reported, not judged): 3 frames, items median 20 max 40, \
         µs median 400 max 900"
    );
}

#[test]
fn the_drain_counts_the_work_later_rounds_find() {
    // Given: a held disposal whose drop holds two more, one after another
    let document = RefCell::new(Document::new(FontSystem::bundle_only()));
    held_chain(2);

    // When
    let drained = drain_held(&document);

    // Then
    assert_eq!((drained.items, held_count()), (3, 0));
    hold_disposed(false);
}

#[test]
fn a_drain_that_never_empties_is_refused_after_its_rounds() {
    // Given: seventeen held disposals, one a round: one more than the rounds
    let document = RefCell::new(Document::new(FontSystem::bundle_only()));
    held_chain(16);

    // When
    let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drain_held(&document)));
    hold_disposed(false); // drops the rest of the chain here, not at thread exit

    // Then
    let message = refused.expect_err("refused");
    let text = message
        .downcast_ref::<String>()
        .expect("a formatted message");
    assert!(text.contains("after 16 rounds"), "{text}");
}

#[test]
fn a_drain_that_empties_in_its_last_round_is_not_refused() {
    // Given: sixteen held disposals, one found in each of the 16 rounds
    let document = RefCell::new(Document::new(FontSystem::bundle_only()));
    held_chain(15);

    // When
    let drained = drain_held(&document);

    // Then
    assert_eq!((drained.items, held_count()), (16, 0));
    hold_disposed(false);
}
