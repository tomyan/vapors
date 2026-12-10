//! Disposing one signal or child owner explicitly costs about the same
//! however many its owner holds, keeps the owner's disposal order, and
//! leaves the owner holding at most about twice what is live.

use std::cell::RefCell;
use std::rc::Rc;

use vapors_signals::{Owner, Signal, on_cleanup, owner_entries_scanned};

/// Entries scanned per dispose, averaged over disposing `n` signals of
/// one owner one at a time, first created first.
#[allow(clippy::cast_precision_loss)] // counts far below 2^52
fn scans_per_signal_dispose(n: usize) -> f64 {
    let owner = Owner::new();
    let signals: Vec<Signal<usize>> = owner.with(|| (0..n).map(Signal::new).collect());
    let before = owner_entries_scanned();
    for signal in signals {
        signal.dispose();
    }
    (owner_entries_scanned() - before) as f64 / n as f64
}

/// The same for `n` child owners of one owner.
#[allow(clippy::cast_precision_loss)] // counts far below 2^52
fn scans_per_child_dispose(n: usize) -> f64 {
    let owner = Owner::new();
    let children: Vec<Owner> = owner.with(|| (0..n).map(|_| Owner::new()).collect());
    let before = owner_entries_scanned();
    for child in children {
        child.dispose();
    }
    (owner_entries_scanned() - before) as f64 / n as f64
}

#[test]
fn disposing_a_signal_scans_a_bounded_number_of_entries_whatever_its_owner_holds() {
    for n in [100, 2000] {
        // When
        let scans = scans_per_signal_dispose(n);

        // Then
        assert!(
            scans < 3.0,
            "{scans} entries scanned per signal dispose of {n}"
        );
    }
}

#[test]
fn disposing_a_child_owner_scans_a_bounded_number_of_entries_whatever_its_parent_holds() {
    for n in [100, 2000] {
        // When
        let scans = scans_per_child_dispose(n);

        // Then
        assert!(
            scans < 3.0,
            "{scans} entries scanned per child dispose of {n}"
        );
    }
}

/// A value that records its name when dropped.
struct Recorded(&'static str, Rc<RefCell<Vec<&'static str>>>);

impl Drop for Recorded {
    fn drop(&mut self) {
        self.1.borrow_mut().push(self.0);
    }
}

#[test]
fn an_owner_disposes_what_is_left_in_reverse_creation_order_after_explicit_disposes() {
    // Given: seven signals and seven child owners, four of each disposed
    // on their own, enough that the owner compacts its lists
    let log = Rc::new(RefCell::new(Vec::new()));
    let owner = Owner::new();
    let names = ["0", "1", "2", "3", "4", "5", "6"];
    let (signals, children) = owner.with(|| {
        let signals: Vec<Signal<Rc<Recorded>>> = names
            .into_iter()
            .map(|name| Signal::new(Rc::new(Recorded(name, log.clone()))))
            .collect();
        let children: Vec<Owner> = names
            .into_iter()
            .map(|name| {
                let child = Owner::new();
                let log = log.clone();
                child.with(|| on_cleanup(move || log.borrow_mut().push(name)));
                child
            })
            .collect();
        (signals, children)
    });
    for i in [1, 2, 4, 5] {
        signals[i].dispose();
        children[i].dispose();
    }
    // the lists hold the three live of each only once they were compacted
    assert_eq!(
        owner.held_entries(),
        6,
        "the owner's lists were not compacted"
    );
    log.borrow_mut().clear();

    // When
    owner.dispose();

    // Then: values are dropped, then cleanups run, each latest first
    assert_eq!(*log.borrow(), ["6", "3", "0", "6", "3", "0"]);
}

#[test]
fn an_owner_holds_at_most_about_twice_its_live_entries_as_they_are_disposed() {
    // Given
    let owner = Owner::new();
    let signals: Vec<Signal<usize>> = owner.with(|| (0..100).map(Signal::new).collect());
    let children: Vec<Owner> = owner.with(|| (0..100).map(|_| Owner::new()).collect());

    for (disposed, (signal, child)) in signals.into_iter().zip(children).enumerate() {
        // When
        signal.dispose();
        child.dispose();

        // Then
        let live = 2 * (99 - disposed);
        let held = owner.held_entries();
        assert!(
            held <= 2 * live + 2,
            "{held} entries held for {live} live after {} disposes",
            disposed + 1
        );
    }
}
