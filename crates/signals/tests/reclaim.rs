//! Holding disposed owners' values for a later drop (`hold_disposed`,
//! `reclaim`): off by default; when on, a disposal that only drops is
//! held and dropped by `reclaim`, oldest first; a disposal with a
//! cleanup is never held, and its cleanup runs inside `dispose`.

use std::cell::RefCell;
use std::rc::Rc;

mod common;

use vapors_signals::{
    Deadline, Effect, Owner, Signal, held_count, hold_disposed, on_cleanup, reclaim, spawn,
};

/// An owner holding `value` in a signal and in an effect's closure.
fn owner_holding(value: &Rc<()>) -> Owner {
    let owner = Owner::new();
    let (in_signal, in_effect) = (Rc::clone(value), Rc::clone(value));
    owner.with(|| {
        let _signal = Signal::new(in_signal);
        let _effect = Effect::new(move || drop(Rc::clone(&in_effect)));
    });
    owner
}

#[test]
fn without_holding_dispose_drops_the_owners_values_before_it_returns() {
    // Given
    let value = Rc::new(());
    let owner = owner_holding(&value);

    // When
    owner.dispose();

    // Then
    assert_eq!(Rc::strong_count(&value), 1);
    assert_eq!(held_count(), 0);
}

#[test]
fn with_holding_dispose_keeps_the_values_until_reclaim() {
    // Given
    hold_disposed(true);
    let value = Rc::new(());
    let owner = owner_holding(&value);

    // When
    owner.dispose();

    // Then
    assert_eq!(Rc::strong_count(&value), 3, "held: signal and effect");
    assert_eq!(held_count(), 1);
    assert!(!reclaim(1), "nothing left after one");
    assert_eq!(Rc::strong_count(&value), 1);
    hold_disposed(false);
}

#[test]
fn reclaim_drops_at_most_its_budget_oldest_first() {
    // Given
    hold_disposed(true);
    let (first, second) = (Rc::new(()), Rc::new(()));
    owner_holding(&first).dispose();
    owner_holding(&second).dispose();

    // When
    let left = reclaim(1);

    // Then
    assert!(left);
    assert_eq!(Rc::strong_count(&first), 1);
    assert_eq!(Rc::strong_count(&second), 3);
    hold_disposed(false);
}

#[test]
fn turning_holding_off_drops_what_is_held() {
    // Given
    hold_disposed(true);
    let value = Rc::new(());
    owner_holding(&value).dispose();

    // When
    hold_disposed(false);

    // Then
    assert_eq!(Rc::strong_count(&value), 1);
    assert_eq!(held_count(), 0);
}

#[test]
fn with_holding_a_disposal_with_a_cleanup_drops_then_cleans_up_inside_dispose() {
    // Given: today's order is values dropped, then cleanups run
    hold_disposed(true);
    let value = Rc::new(());
    let seen = Rc::new(RefCell::new(None));
    let owner = owner_holding(&value);
    let record = Rc::clone(&seen);
    let probe = Rc::downgrade(&value);
    owner.with(|| {
        on_cleanup(move || {
            *record.borrow_mut() = Some(probe.strong_count());
        });
    });

    // When
    owner.dispose();

    // Then
    assert_eq!(*seen.borrow(), Some(1), "the cleanup ran after the drops");
    assert_eq!(Rc::strong_count(&value), 1);
    assert_eq!(held_count(), 0);
    hold_disposed(false);
}

#[test]
fn with_holding_an_effects_next_run_drops_what_its_last_run_made() {
    // Given: each run makes a signal holding the value
    hold_disposed(true);
    let value = Rc::new(());
    let made = Rc::clone(&value);
    let owner = Owner::new();
    let trigger = owner.with(|| Signal::new(0));
    owner.with(|| {
        let _effect = Effect::new(move || {
            let _ = trigger.get();
            let _kept = Signal::new(Rc::clone(&made));
        });
    });

    // When
    trigger.set(1);

    // Then: the first run's signal is gone, the second's is live
    assert_eq!(
        Rc::strong_count(&value),
        3,
        "the closure's and one signal's"
    );
    assert_eq!(held_count(), 0);
    owner.dispose();
    hold_disposed(false);
}

/// A value that disposes its owner when dropped, as a hand-written
/// component not mounted with `owned_by_parent()` does.
struct DisposesOnDrop(Owner);

impl Drop for DisposesOnDrop {
    fn drop(&mut self) {
        self.0.dispose();
    }
}

#[test]
fn a_cleanup_reached_only_through_a_held_value_runs_when_reclaim_drops_it() {
    // Given: an inner owner with a cleanup, kept only in an outer owner's
    // signal (DEC-B-F1: a documented limit, pinned so a change is chosen)
    hold_disposed(true);
    let cleaned = Rc::new(RefCell::new(false));
    let inner = Owner::new();
    let mark = Rc::clone(&cleaned);
    inner.with(|| on_cleanup(move || *mark.borrow_mut() = true));
    let outer = Owner::new();
    outer.with(|| {
        let _signal = Signal::new(Rc::new(DisposesOnDrop(inner)));
    });

    // When
    outer.dispose();
    let ran_at_dispose = *cleaned.borrow();
    let _ = reclaim(usize::MAX);

    // Then
    assert!(!ran_at_dispose, "the outer disposal is held");
    assert!(*cleaned.borrow(), "the inner cleanup ran at reclaim");
    hold_disposed(false);
}

#[test]
fn with_holding_a_disposal_owning_a_task_drops_inside_dispose() {
    // Given: an owner with a value and a task that never completes
    let _wakes = common::hook();
    hold_disposed(true);
    let value = Rc::new(());
    let owner = Owner::new();
    let kept = Rc::clone(&value);
    owner.with(|| {
        let _signal = Signal::new(kept);
        spawn(Deadline::User, std::future::pending::<Result<(), String>>());
    });

    // When
    owner.dispose();

    // Then: not held, so its value and task went with the disposal
    assert_eq!((Rc::strong_count(&value), held_count()), (1, 0));
    hold_disposed(false);
}
