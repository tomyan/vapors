//! What a removal frees, held for a later drop (DEC-B-RECLAIM).
//!
//! Off by default: `Dom::remove` drops the freed nodes and forgets
//! what is kept for them before it returns. A document holding
//! ([`Document::hold_freed`], which `ElementsApp` turns on) keeps the
//! freed nodes and the ids whose used styles are to be forgotten, and
//! drops and forgets them when [`Document::reclaim`] is called, after
//! the frame is presented. What a reader can observe stays at the
//! removal: marks, focus, scene entries, detaching, the refusal and mark
//! sets, the shapes' uses and the slot freed for reuse, so the ids later
//! nodes get are the same with and without holding. Kept maps that are
//! iterated or tested for emptiness are never deferred; `used` is
//! read by id only, and a freed id is never live again. Each held
//! `used` entry keeps its shared style alive (`SharedUsed::sweep`
//! keeps an entry that is still referenced), so shared styles a removal
//! released are swept at the first restyle after `reclaim`, not at the
//! removal's.

use crate::document::Document;

#[cfg(test)]
#[path = "reclaim_tests.rs"]
mod tests;

impl Document {
    /// Turns holding what removals free on or off. Off drops and forgets
    /// what is held.
    pub fn hold_freed(&mut self, on: bool) {
        let held = self.held_count();
        if !on {
            self.forget_held_used(usize::MAX);
        }
        self.arena.hold_freed(on);
        self.unsettle_shared(held);
    }

    /// Drops up to `budget` held nodes and forgets up to `budget` held
    /// ids' used styles, the first freed first. True when some are still
    /// held.
    #[must_use]
    pub fn reclaim(&mut self, budget: usize) -> bool {
        let held = self.held_count();
        let ids_left = self.forget_held_used(budget);
        let nodes_left = self.arena.drop_held(budget);
        self.unsettle_shared(held);
        ids_left + nodes_left > 0
    }

    /// Held nodes or ids dropped since `held_before` was counted release
    /// holders of kept styles and note nothing: the next quiet update
    /// sweeps (`Shared::sweep_if_owed`).
    fn unsettle_shared(&mut self, held_before: usize) {
        if self.held_count() == held_before {
            return;
        }
        if let Some(kept) = self.kept.as_mut() {
            kept.shared.unsettle();
        }
    }

    /// The freed nodes and used-style ids held now, for counters
    /// (`vapors-perf` reports what each sample's drain dropped).
    #[must_use]
    pub fn held_count(&self) -> usize {
        let ids = self
            .kept
            .as_ref()
            .map_or(0, |kept| kept.used_forgotten.len());
        self.arena.held_len() + ids
    }

    /// Forgets up to `budget` held ids' used styles; the ids left.
    fn forget_held_used(&mut self, budget: usize) -> usize {
        let Some(kept) = self.kept.as_mut() else {
            return 0;
        };
        let count = budget.min(kept.used_forgotten.len());
        for node in kept.used_forgotten.drain(..count) {
            kept.used.remove(&node);
        }
        kept.used_forgotten.len()
    }
}
