//! When the text cache trims, and how far: over
//! the cap, at an update's start or once per update on an insert; and
//! GRACE updates after a shrink is first seen, whether or not anything
//! trimmed before. No maps here: `text_kept.rs` trims, `text_cache.rs`
//! wires the two.
//!
//! Bound after any trim: the held bytes it measured, the cap, and what
//! the last two updates asked for. Limits:
//! - held bytes are measured only at a trim. After a partial shrink
//!   (the shown count at or above half the peak) or a rewrap, text the
//!   paint stopped holding still counts as held until the next trim, so
//!   unheld bytes may exceed the cap by that text until an insert or an
//!   update start takes the maps over that bound.
//! - held entries are stamped as asked only by a trim. A page shown for
//!   many updates with no trim keeps the update it was built at, so once
//!   hidden, a cap trim may take it before unheld text asked since.
//! - nothing runs between updates: an idle app, which makes none, keeps
//!   what the cache held at its last update.

use crate::layout::text_kept::Trimmed;

/// A shrink seen at update s is freed at the start of s + GRACE. A
/// search of up to four keys, then cleared, finds the page's text: the
/// shrink is seen at the second key's update (s), and the clear after
/// the fourth key is s + 3; with GRACE 3 the clear itself would free it.
pub(crate) const GRACE: u64 = 4;

/// A trim to run: entries asked before `since` may go, down to
/// `target` unheld bytes; then, when `then_cap`, the cap trim if the
/// maps are still over (the shrink trim keeps the asks of every update
/// since the shrink was seen, which may be more than the last two).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Trim {
    pub(crate) since: u64,
    pub(crate) target: usize,
    pub(crate) then_cap: bool,
}

/// The cap, the update under way, and what the last trim and the shown
/// counts since tell the next decision.
#[derive(Clone, Debug)]
pub(crate) struct Budget {
    cap: usize,
    update: u64,
    /// The held bytes the last trim measured.
    held_at_trim: usize,
    /// The update whose insert last trimmed: one insert trim per update.
    insert_trimmed: u64,
    /// The most a paint has shown since the last shrink trim.
    peak_shown: usize,
    /// The update that first saw the last paint show under half of
    /// `peak_shown`, while the shrink stands.
    shrink_seen: Option<u64>,
}

impl Budget {
    /// A budget allowing `cap` unheld bytes.
    pub(crate) fn new(cap: usize) -> Self {
        Self {
            cap,
            update: 0,
            held_at_trim: 0,
            insert_trimmed: 0,
            peak_shown: 0,
            shrink_seen: None,
        }
    }

    /// Starts update `update` (each map's own count, which a trim's
    /// `since` is read against), the last paint having shown `shown`
    /// values and the maps holding `bytes`: the trim to run first, if any.
    pub(crate) fn begin(&mut self, update: u64, shown: usize, bytes: usize) -> Option<Trim> {
        self.update += 1;
        assert_eq!(
            update, self.update,
            "the maps' update count and the budget's disagree"
        );
        self.shrink(shown)
            .or_else(|| self.over(bytes).then(|| self.cap_trim()))
    }

    /// After an insert left the maps holding `bytes`: the trim to run, at
    /// most one an update.
    pub(crate) fn inserted(&mut self, bytes: usize) -> Option<Trim> {
        if !self.over(bytes) || self.insert_trimmed == self.update {
            return None;
        }
        self.insert_trimmed = self.update;
        Some(self.cap_trim())
    }

    /// Records what a trim measured and left.
    pub(crate) fn trimmed(&mut self, trimmed: Trimmed) {
        self.held_at_trim = trimmed.held;
    }

    /// A shrink is a paint showing under half of the most shown since
    /// the last shrink trim; the shown count coming back to half of that
    /// ends it. The update that first sees one trims to the cap, so the
    /// held bytes are measured with the hidden text unheld and what it
    /// hid is kept only within the cap; GRACE updates later, if it
    /// stands, the shrink trim frees what the updates before it asked
    /// for and nothing holds.
    fn shrink(&mut self, shown: usize) -> Option<Trim> {
        self.peak_shown = self.peak_shown.max(shown);
        let shrunk = shown < self.peak_shown / 2;
        match self.shrink_seen {
            None if shrunk => {
                self.shrink_seen = Some(self.update);
                return Some(self.cap_trim());
            }
            Some(_) if !shrunk => self.shrink_seen = None,
            Some(seen) if self.update - seen >= GRACE => {
                self.shrink_seen = None;
                self.peak_shown = shown;
                return Some(Trim {
                    since: seen,
                    target: 0,
                    then_cap: true,
                });
            }
            _ => {}
        }
        None
    }

    /// The trim to run once this update's paint, showing `shown`, is
    /// kept. A paint that hides text by the shrink rule (see
    /// [`Self::hidden`]) before any update has seen the shrink trims
    /// unheld text to a quarter of the cap at once (16 MiB at the 64 MiB
    /// cap), so nothing the app allocates after this update comes before
    /// it; held text is never taken. The next update still sees the
    /// shrink, and its shrink trim still comes `GRACE` updates later.
    pub(crate) fn painted(&self, shown: usize) -> Option<Trim> {
        (self.shrink_seen.is_none() && self.hidden(shown)).then_some(Trim {
            since: self.update,
            target: self.cap / 4,
            then_cap: false,
        })
    }

    /// Whether a paint showing `shown` hides text: under half of the
    /// most shown since the last shrink trim, the rule the next update
    /// judges a shrink by, so a paint that shows the page again hides
    /// nothing.
    fn hidden(&self, shown: usize) -> bool {
        shown < self.peak_shown.max(shown) / 2
    }

    /// Allows `cap` unheld bytes from now on, for tests at a small scale.
    #[cfg(test)]
    pub(crate) fn set_cap(&mut self, cap: usize) {
        self.cap = cap;
    }

    /// The cap trim, when the maps holding `bytes` are over the cap.
    pub(crate) fn over_cap(&self, bytes: usize) -> Option<Trim> {
        self.over(bytes).then(|| self.cap_trim())
    }

    /// Whether the maps hold more than the held bytes the last trim
    /// measured and the cap.
    fn over(&self, bytes: usize) -> bool {
        bytes > self.held_at_trim.saturating_add(self.cap)
    }

    /// Down to three quarters of the cap, from what the last update and
    /// this one did not ask for: the quarter left keeps the next trim at
    /// least a quarter of the cap of inserts away.
    fn cap_trim(&self) -> Trim {
        Trim {
            since: self.update.saturating_sub(1),
            target: self.cap / 4 * 3,
            then_cap: false,
        }
    }
}

#[cfg(test)]
#[path = "text_budget_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "text_budget_painted_tests.rs"]
mod painted_tests;
