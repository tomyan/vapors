//! What removals free and disposals release, dropped after the present
//! (DEC-B-RECLAIM): `ElementsApp::new` turns holding on for its
//! document and for this thread's signals, so removing rows inside an
//! input does not drop their nodes and values there. After each present
//! (`App::drawn`) the app drops up to a budget of each; when some are
//! left it wakes the task waker, and the wake (`App::tasks_woken`) drops
//! the next budget, until none is left. No frame is drawn for dropping
//! itself; when something was held, the document's change flag is taken
//! after dropping it and a frame asked for if it is set (a cleanup
//! reached through a held value may write the document). Input
//! never drops held work, so a click that comes before the drain ends
//! leaves the rest for after the next present. An app that wraps this
//! one forwards `App::drawn`; without it the held work waits for a task
//! wake or for the app to drop.

use std::cell::RefCell;
use std::rc::Rc;

use vapors_elements::Document;
use vapors_platform::Platform;

use super::ElementsApp;

/// Items dropped per call, of each kind: held nodes, held used-style
/// ids, held disposals. Measured on the 3000-order click-filter (pair
/// probe against b654f189, 2026-12-18, on a loaded machine): every hide
/// took four calls at this budget (`drawn` and three wakes), 3.0 to 8.2
/// ms for all four, median 4.0, so about 1 ms a call. That is how long
/// an input arriving during a call waits for it; a smaller budget
/// shortens the wait and adds wakes. A held disposal is one
/// `Owner::dispose` with all it owns: keyed `{for}` disposes each row on
/// its own, as here, but one disposal of a parent owning many rows is
/// one item, so a call holding it takes longer.
pub(super) const BUDGET: usize = 4096;

/// Turns holding on for `document` and for this thread's signals, until
/// the guard is dropped.
pub(super) fn hold(document: &Rc<RefCell<Document>>) -> Holding {
    document.borrow_mut().hold_freed(true);
    vapors_signals::hold_disposed(true);
    Holding {
        document: Rc::clone(document),
    }
}

/// While it lives, the document holds what removals free and this
/// thread's signals hold disposals. Dropping it turns both off, dropping
/// what is held, disposals first: then rather than at thread exit, when
/// a held value's drop could reach the signals runtime after its
/// thread-local is gone, and so a document kept after the app frees
/// eagerly again instead of holding with nothing to drain it. Signals
/// holding is per thread, not per app: dropping one of two apps on a
/// thread turns it off for both (they then drop eagerly, as without
/// holding).
pub(super) struct Holding {
    document: Rc<RefCell<Document>>,
}

impl Drop for Holding {
    fn drop(&mut self) {
        vapors_signals::hold_disposed(false);
        self.document.borrow_mut().hold_freed(false);
    }
}

impl ElementsApp {
    /// Drops up to a budget of what is held, disposals first, as a
    /// removal disposes its rows before it removes their nodes; wakes
    /// the task waker when some is left, and asks for a frame when the
    /// document is marked changed afterwards. Nothing held: nothing
    /// asked, and the change flag is left for the event path.
    pub(super) fn reclaim_some(&mut self, platform: &Platform) {
        if vapors_signals::held_count() + self.document.borrow().held_count() == 0 {
            return;
        }
        let _ = vapors_signals::reclaim(BUDGET);
        let freed_left = self.document.borrow_mut().reclaim(BUDGET);
        // after both: dropping a node can hold a new disposal
        if freed_left || vapors_signals::held_count() > 0 {
            // LoopClosed: the loop is gone, and what is held with it
            let _ = platform.task_waker().wake();
        }
        // a cleanup reached through a held value (DEC-B-F1) may have
        // changed the document; any change marked since the last frame
        // took the flag is drawn
        if self.document.borrow_mut().take_changed() {
            platform.request_redraw();
        }
    }
}
