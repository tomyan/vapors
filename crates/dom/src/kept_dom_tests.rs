use std::cell::RefCell;
use std::rc::Rc;

use vapors_signals::{Effect, Owner, Signal};

use super::keep;

#[test]
fn holes_under_one_owner_share_one_clone() {
    // Given
    let (dom, owner) = (Rc::new(RefCell::new(0_u8)), Owner::new());

    // When
    owner.with(|| {
        keep(&dom);
        keep(&dom);
        keep(&dom);
    });

    // Then
    assert_eq!(
        Rc::strong_count(&dom),
        2,
        "one shared clone; reproduce: cargo nextest run -p vapors-dom kept_dom"
    );
    owner.dispose();
}

#[test]
fn each_owner_gets_its_own_clone_and_drops_it_at_its_disposal() {
    // Given
    let dom = Rc::new(RefCell::new(0_u8));
    let (first, second) = (Owner::new(), Owner::new());

    // When
    first.with(|| keep(&dom));
    second.with(|| keep(&dom));
    let both = Rc::strong_count(&dom);
    first.dispose();
    let one = Rc::strong_count(&dom);
    second.dispose();

    // Then
    assert_eq!(
        (both, one, Rc::strong_count(&dom)),
        (3, 2, 1),
        "reproduce: cargo nextest run -p vapors-dom kept_dom"
    );
}

#[test]
fn an_owner_entered_again_after_another_keeps_its_dom_until_disposed() {
    // Given
    let dom = Rc::new(RefCell::new(0_u8));
    let (outer, inner) = (Owner::new(), Owner::new());

    // When
    outer.with(|| keep(&dom));
    inner.with(|| keep(&dom));
    outer.with(|| keep(&dom));
    inner.dispose();

    // Then
    assert_eq!(
        Rc::strong_count(&dom),
        3,
        "the outer owner holds two, entered again after the inner one; reproduce: cargo nextest run -p vapors-dom kept_dom"
    );
    outer.dispose();
    assert_eq!(
        Rc::strong_count(&dom),
        1,
        "every clone dropped with its owner"
    );
}

#[test]
fn an_effect_scope_run_again_gets_a_new_clone_for_the_one_its_rerun_dropped() {
    // Given
    let (dom, source, owner) = (Rc::new(RefCell::new(0_u8)), Signal::new(0), Owner::new());
    let held = Rc::clone(&dom);
    owner.with(|| {
        Effect::new(move || {
            let _ = source.get();
            keep(&held);
        });
    });

    // When
    source.set(1);

    // Then
    assert_eq!(
        Rc::strong_count(&dom),
        3,
        "the effect's own clone and its scope's new keeper; reproduce: cargo nextest run -p vapors-dom kept_dom"
    );
    owner.dispose();
}

#[test]
fn two_doms_under_one_owner_each_get_a_clone() {
    // Given
    let (first, second, owner) = (
        Rc::new(RefCell::new(0_u8)),
        Rc::new(RefCell::new(0_u8)),
        Owner::new(),
    );

    // When
    owner.with(|| {
        keep(&first);
        keep(&second);
    });

    // Then
    let counts = (Rc::strong_count(&first), Rc::strong_count(&second));
    assert_eq!(
        counts,
        (2, 2),
        "reproduce: cargo nextest run -p vapors-dom kept_dom"
    );
    owner.dispose();
}
