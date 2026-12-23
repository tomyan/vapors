//! The dom clone a scope of set-once text holes shares (E554). Not for
//! use outside generated code.
//!
//! A hole with an effect keeps a clone of the dom in its effect until
//! its owner is disposed, and a generated component holds no dom
//! itself, so those clones keep the `Document` alive, and the listener
//! closures it owns, until the component is disposed. A hole set once
//! (`text_hole`) needs no effect, so [`keep`] gives the current owner
//! one effect holding one clone, the first time a set-once hole mounts
//! under it. Disposal drops an owner's effects newest first, so this
//! effect, created where the scope's first hole effect was, drops where
//! that effect did: the dom's last clone in the scope goes at the same
//! point, and never later than the scope's disposal.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use vapors_signals::{Effect, Owner};

/// The last clone [`keep`] made on this thread.
struct Last {
    owner: Owner,
    /// The dom's address, to tell two doms under one owner apart.
    dom: *const (),
    /// Dead once the effect holding the clone is dropped, as when the
    /// owner is an effect's scope emptied for its next run.
    alive: Weak<()>,
}

thread_local! {
    static LAST: RefCell<Option<Last>> = const { RefCell::new(None) };
}

/// Gives the current owner one effect holding a clone of `dom`, unless
/// the last call made one for the same owner and dom and it still
/// lives. Under no owner every call makes one, as each hole's own
/// effect would. A scope entered again after a nested one may get a
/// second clone; never none.
pub fn keep<D: ?Sized + 'static>(dom: &Rc<RefCell<D>>) {
    let owner = Owner::current();
    let address = Rc::as_ptr(dom).cast::<()>();
    if owner.is_some_and(|owner| already_kept(owner, address)) {
        return;
    }
    let (token, dom) = (Rc::new(()), Rc::clone(dom));
    if let Some(owner) = owner {
        let alive = Rc::downgrade(&token);
        LAST.set(Some(Last {
            owner,
            dom: address,
            alive,
        }));
    }
    Effect::new(move || {
        let _ = (&token, &dom);
    });
}

/// Whether the last clone made was for `owner` and the dom at
/// `address`, and its effect still lives.
fn already_kept(owner: Owner, address: *const ()) -> bool {
    LAST.with_borrow(|last| {
        last.as_ref().is_some_and(|last| {
            last.owner == owner && last.dom == address && last.alive.strong_count() > 0
        })
    })
}

#[cfg(test)]
#[path = "kept_dom_tests.rs"]
mod tests;
