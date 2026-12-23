//! What the E544 test pages (`tests/pages/hole_row.wisp`,
//! `text_row.wisp`) call from their scripts: the row's owner, an author
//! type whose text reads a signal, and one whose drop is logged.

use std::cell::RefCell;
use std::fmt;

use vapors_signals::{Owner, Signal, unowned};

thread_local! {
    static OWNERS: RefCell<Vec<Owner>> = const { RefCell::new(Vec::new()) };
    static DROPS: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    static PRICE: Signal<u32> = unowned(|| Signal::new(1));
    static SHOWN: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

/// Records the current owner: called by a probe row's script, which
/// runs with the row's component owner current.
pub(crate) fn record() {
    let owner = Owner::current().expect("a component's script runs under its owner");
    OWNERS.with(|owners| owners.borrow_mut().push(owner));
}

/// The owners recorded so far, leaving none.
pub(super) fn owners() -> Vec<Owner> {
    OWNERS.with(|owners| std::mem::take(&mut *owners.borrow_mut()))
}

/// Sets the price every `Price` shows.
pub(super) fn set_price(cents: u32) {
    PRICE.with(|price| price.set(cents));
}

/// An author type whose `Display` reads a signal: its hole must stay
/// live. Each showing logs its row, so the order its effects run in
/// across rows can be compared (A235 R7(b)).
#[derive(Clone)]
pub(crate) struct Price(usize);

impl Price {
    pub(crate) fn new(index: usize) -> Self {
        Self(index)
    }
}

impl fmt::Display for Price {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        SHOWN.with(|shown| shown.borrow_mut().push(self.0));
        write!(f, "£{}", PRICE.with(Signal::get))
    }
}

/// The rows whose price was shown so far, in order, leaving none.
pub(super) fn shown() -> Vec<usize> {
    SHOWN.with(|shown| std::mem::take(&mut *shown.borrow_mut()))
}

/// An author type whose drop is logged: its hole keeps its effect, so it
/// drops when the row's disposal drops the effect, as before E544.
#[derive(Clone)]
pub(crate) struct DropLog(usize);

impl DropLog {
    pub(crate) fn new(index: usize) -> Self {
        Self(index)
    }
}

impl fmt::Display for DropLog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "guard {}", self.0)
    }
}

impl Drop for DropLog {
    fn drop(&mut self) {
        DROPS.with(|drops| drops.borrow_mut().push(self.0));
    }
}

/// The indices of the guards dropped so far, leaving none.
pub(super) fn drops() -> Vec<usize> {
    DROPS.with(|drops| std::mem::take(&mut *drops.borrow_mut()))
}
