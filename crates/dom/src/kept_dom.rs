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

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use vapors_signals::{Effect, Owner};

thread_local! {
    /// The owner [`keep`] last gave a clone to on this thread.
    static KEPT_FOR: Cell<Option<Owner>> = const { Cell::new(None) };
}

/// Gives the current owner one effect holding a clone of `dom`, unless
/// the last call was under the same owner. Under no owner every call
/// makes one, as each hole's own effect would. A scope entered again
/// after a nested one may get a second clone; never none.
pub fn keep<D: ?Sized + 'static>(dom: &Rc<RefCell<D>>) {
    let owner = Owner::current();
    if owner.is_some() && KEPT_FOR.get() == owner {
        return;
    }
    KEPT_FOR.set(owner);
    let dom = Rc::clone(dom);
    Effect::new(move || {
        let _ = &dom;
    });
}

#[cfg(test)]
#[path = "kept_dom_tests.rs"]
mod tests;
