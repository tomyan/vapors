//! Off-screen rows built as their own box alone. A row
//! whose descendants a row bound (`row_bound.rs`) proves stay inside
//! it, in a list where its content sizes nothing outside it
//! (`row_defer_decide.rs`), needs no descendant box while no part of it
//! shows. After each pass of an update the rows whose box, widened by
//! the bound's ink reach, meets its list's window (the viewport and
//! what the list's y clips show, `row_defer_window.rs`) are found
//! (`row_defer_seek.rs`); one that has no boxes is marked and the update
//! runs another pass before it returns. A reader that asks the paint
//! for a node under a deferred row (a public rect query, the focused or
//! hovered element, a pointer's capture) is answered from the row's
//! record (`row_record.rs`, `painted_rows.rs`). While an accessibility
//! consumer is attached nothing is deferred: its mirror reads boxes by
//! slot. Nothing a reader of the page can observe differs from building
//! every box (`row_defer_tests.rs`); a row not proven is built.

use std::cell::RefCell;
use std::rc::Rc;

use vapors_dom::NodeId;

use crate::document::Document;
use crate::update::Viewport;

#[path = "row_defer_decide.rs"]
mod decide;
#[path = "row_defer_expect.rs"]
mod expect;
#[path = "row_defer_order.rs"]
mod order;
#[path = "row_defer_passes.rs"]
mod passes;
#[path = "row_defer_seek.rs"]
mod seek;
#[path = "row_defer_window.rs"]
mod window;

pub(crate) use decide::Rows;

/// The most passes one update takes to settle which rows are built: the
/// first builds the rows expected on screen, the second those the first
/// pass's boxes show to be there. A third is needed only when building
/// a row's descendants moves a row, which the proof excludes. Nothing
/// else changes between passes: the hover moves after the last
/// (`row_defer_passes.rs`). An update that has not settled by then
/// builds every row and defers none again (`Document::refuse_rows`).
const MAX_PASSES: usize = 3;

/// The pass limit's state for a document.
#[derive(Default)]
struct Limit {
    /// Whether an update did not settle within [`MAX_PASSES`]: no row
    /// of this document is deferred again.
    refused: bool,
    /// Has every settle answer that another pass is owed, to reach the
    /// limit.
    #[cfg(test)]
    forced: bool,
}

/// What a document keeps of its deferred rows between updates.
pub(crate) struct RowDefer {
    /// Off, in tests alone: every row is built in full, the reference a
    /// deferring document is compared with.
    on: bool,
    /// Whether the last pass begun deferred nothing: an accessibility
    /// consumer was attached, or deferral is refused.
    blocked: bool,
    /// Whether an update's passes are running: the hover stands until
    /// the last has settled.
    hover_held: bool,
    /// What reaching [`MAX_PASSES`] left.
    limit: Limit,
    /// Shared with each paint, which reads a deferred row's
    /// descendants through it (`painted_rows.rs`).
    rows: Rc<RefCell<Rows>>,
}

impl Default for RowDefer {
    fn default() -> Self {
        Self {
            on: true,
            blocked: false,
            hover_held: false,
            limit: Limit::default(),
            rows: Rc::default(),
        }
    }
}

impl RowDefer {
    /// What the box build asks about each element; `None` while off.
    pub(crate) fn asked(&self) -> Option<&RefCell<Rows>> {
        self.on.then_some(&*self.rows)
    }

    /// Whether the hover stands for now: a pass of an update may follow.
    pub(crate) fn holds_hover(&self) -> bool {
        self.hover_held
    }

    /// Gives a paint's `rows` the rows to read through, `None` while
    /// off. A paint kept from the last update holds them already.
    pub(crate) fn share(&self, rows: &mut Option<Rc<RefCell<Rows>>>) {
        if rows.is_some() != self.on {
            *rows = self.on.then(|| Rc::clone(&self.rows));
        }
    }
}

/// Runs `check`, a build that checks an update's, with `rows` read
/// and not written: it is answered what the update decided, so a debug
/// build's rows are a release build's.
///
/// A relaxed guard: the check builds (the layout check, the region
/// check, the rebuild check) then compare a deferred row with a
/// deferred row, and none of them lays a deferred row's descendants
/// out in full. What holds that instead: the row bound against the
/// full layout (`row_shadow.rs`, `row_bound_tests.rs`) and each
/// `row_defer_*_tests.rs` page against the same page with every box
/// built. It would be retired by a check build that builds every row
/// and compares the rows the update deferred through their records.
#[cfg(any(test, debug_assertions))]
pub(crate) fn checking<T>(rows: Option<&RefCell<Rows>>, check: impl FnOnce() -> T) -> T {
    let _checking = rows.map(Checking::begin);
    check()
}

/// The rows held as checked until dropped, also when a check panics;
/// what they were before is put back, so one check may hold another.
#[cfg(any(test, debug_assertions))]
struct Checking<'a>(&'a RefCell<Rows>, bool);

#[cfg(any(test, debug_assertions))]
impl<'a> Checking<'a> {
    fn begin(rows: &'a RefCell<Rows>) -> Self {
        let before = std::mem::replace(&mut rows.borrow_mut().checking, true);
        Self(rows, before)
    }
}

#[cfg(any(test, debug_assertions))]
impl Drop for Checking<'_> {
    fn drop(&mut self) {
        self.0.borrow_mut().checking = self.1;
    }
}

/// Notes `node` built with no box.
pub(crate) fn unboxed(source: &crate::layout::Source<'_>, node: NodeId) {
    if let Some(rows) = source.rows {
        rows.borrow_mut().unboxed(source.arena, node);
    }
}

/// Whether `node` is a row left as its own box alone. Never when it is
/// built `shallow`, its children's boxes kept: a deferred row has none.
pub(crate) fn defers(source: &crate::layout::Source<'_>, node: NodeId, shallow: bool) -> bool {
    let rows = source.rows.filter(|_| !shallow);
    rows.is_some_and(|rows| rows.borrow_mut().defers(source.arena, source.used, node))
}

impl Document {
    /// After a pass's layout: the deferred rows whose node-free instances
    /// changed and were not built again (`row_defer_written.rs`), a row
    /// having a box when the paint holds one of its own. Reads the
    /// instances written since the last check, which an update refused
    /// before it leaves for the next.
    fn instances_checked(&mut self) {
        let written = std::mem::take(&mut self.instances.writes);
        let painted = self.painted.as_ref();
        let boxed = |row| painted.is_some_and(|painted| painted.has_own_box(row));
        let mut rows = self.row_defer.rows.borrow_mut();
        let found = rows.written_mismatches(&self.arena, &boxed, written);
        #[cfg(debug_assertions)]
        rows.assert_agrees(&self.arena, &boxed, &found);
        decide::written::refuse_mismatched(&found);
    }

    /// Whether `node` is a deferred row or under one: a node-free
    /// instance whose record such a row holds (`instance_restyle.rs`).
    pub(crate) fn in_deferred_row(&self, node: NodeId) -> bool {
        let mut rows = self.row_defer.rows.borrow_mut();
        rows.is_deferred(node) || rows.row_of(node).is_some()
    }

    /// Defers rows from the next update when `on`; every box is built
    /// again then.
    #[cfg(test)]
    pub(crate) fn defer_rows(&mut self, on: bool) {
        self.row_defer.on = on;
        self.boxes.marks.all = true;
        self.note_change();
    }

    /// How many rows the last update left without descendant boxes.
    #[cfg(test)]
    pub(crate) fn deferred_rows(&self) -> usize {
        self.row_defer.rows.borrow().deferred()
    }

    /// How many rows noted as holding node-free instances are not
    /// deferred: each is checked on every pass for nothing.
    #[cfg(all(test, feature = "e712-node-free"))]
    pub(crate) fn instanced_not_deferred(&self) -> usize {
        self.row_defer.rows.borrow().instanced_not_deferred()
    }

    /// Whether `row` is built as its own box alone after the last update
    /// (read by the node-free paint and row tests only).
    #[cfg(test)]
    pub(crate) fn is_deferred(&self, row: NodeId) -> bool {
        self.row_defer.rows.borrow().is_deferred(row)
    }

    /// How many updates took more than one pass.
    #[cfg(test)]
    pub(crate) fn updates_repeated(&self) -> usize {
        self.row_defer.rows.borrow().repeated
    }

    /// How many times a row was decided deferred.
    #[cfg(test)]
    pub(crate) fn rows_decided(&self) -> usize {
        self.row_defer.rows.borrow().decisions
    }

    /// How many times the rows on screen were sought.
    #[cfg(test)]
    pub(crate) fn rows_sought(&self) -> usize {
        self.row_defer.rows.borrow().sought
    }

    /// How many times a list's rows were read from the tree in order.
    #[cfg(test)]
    pub(crate) fn row_orders_read(&self) -> usize {
        self.row_defer.rows.borrow().order.reads
    }

    /// Before a pass: what the bound reads, whether anything may be
    /// deferred, and the marks a deferred row needs.
    fn begin_pass(&mut self, viewport: Viewport, first: bool) {
        let blocked = self.rows_blocked();
        self.row_defer.blocked = blocked;
        let mut rows = self.row_defer.rows.borrow_mut();
        rows.begin(self.fonts.bundle(), viewport.scale, blocked, first);
        if first {
            // rows the last settle found off screen are asked again
            for row in rows.take_leaving() {
                self.boxes.marks.mark(row);
            }
        }
        if blocked {
            // every deferred row is built now
            for row in rows.take_deferred() {
                self.boxes.marks.mark(row);
            }
        }
        // a list that lost rows may be one no longer: its rows are asked again
        for row in rows.no_longer_listed(&self.arena) {
            self.boxes.marks.mark(row);
        }
        // an insert or a remove under a deferred row has no child boxes
        // to keep: the row is built again whole, and asked again
        self.boxes.marks.whole_where(|node| rows.is_deferred(node));
        if first {
            rows.note_lists_marked(&self.arena, &self.boxes.marks);
        }
    }

    /// Whether nothing may be deferred now: an accessibility consumer
    /// is attached, or an update did not settle (`row_defer_passes.rs`).
    fn rows_blocked(&self) -> bool {
        self.ax.owner.attached() || self.row_defer.limit.refused
    }

    /// Whether an update is one pass with no row sought: the document
    /// defers none, or nothing changed (`quiet`, `update_quiet.rs`) and
    /// an accessibility consumer neither came nor went.
    pub(crate) fn rows_settled(&self, quiet: Option<u64>) -> bool {
        let unchanged = quiet.is_some() && self.row_defer.blocked == self.rows_blocked();
        !self.row_defer.on || unchanged
    }

    /// After a pass: marks the deferred rows that meet their list's window to
    /// be built; whether any was, so another pass is owed.
    fn settle_rows(&mut self, viewport: Viewport) -> bool {
        let Some(painted) = self.painted.as_ref() else {
            return false;
        };
        let mut rows = self.row_defer.rows.borrow_mut();
        let show = rows.settle(&self.arena, painted, viewport.height);
        drop(rows);
        for &row in &show {
            self.boxes.marks.mark(row);
        }
        if !show.is_empty() {
            // the next pass is not a quiet one
            self.note_change();
        }
        !show.is_empty()
    }
}

#[cfg(test)]
#[path = "row_defer_tests.rs"]
mod tests;
