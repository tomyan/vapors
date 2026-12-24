//! A map of values kept between updates, each with the update that last
//! asked for it and its estimated bytes, and the trim of a pair of such
//! maps under one budget (`text_budget.rs` decides
//! when a trim runs and how far, `text_cache.rs` gives the bound). A
//! value something outside the map holds is never dropped.

use std::collections::BTreeMap;
use std::hash::Hash;
use std::rc::Rc;

use rustc_hash::FxHashMap;

/// Whether something outside the map holds a value, so a trim keeps it.
pub(crate) trait Held {
    fn held(&self) -> bool;
}

impl<T> Held for Rc<T> {
    /// A kept paint holds the layouts it shows.
    fn held(&self) -> bool {
        Rc::strong_count(self) > 1
    }
}

/// Values by key, each with the update that last asked for it and the
/// bytes it is estimated to hold.
#[derive(Clone)]
pub(crate) struct Kept<K, V> {
    pub(super) entries: FxHashMap<K, Entry<V>>,
    /// The update under way, counting from 1 (`begin`).
    update: u64,
    /// The bytes the entries are estimated to hold, each fixed when
    /// inserted.
    bytes: usize,
    /// The trim under way, counting from 1 (`trim_pair`): an entry kept
    /// for a held entry of the other map counts as held in that trim
    /// alone, not in a later trim of the same update.
    trim: u64,
}

#[derive(Clone)]
pub(crate) struct Entry<V> {
    pub(super) value: V,
    pub(super) asked: u64,
    /// The bytes the value is estimated to hold.
    pub(super) bytes: usize,
    /// The trim that last found the value kept for a held entry of the
    /// other map: it counts as held in that trim; 0 is none.
    pub(super) kept_for: u64,
}

impl<K, V> Default for Kept<K, V> {
    fn default() -> Self {
        Self {
            entries: FxHashMap::default(),
            update: 0,
            bytes: 0,
            trim: 0,
        }
    }
}

/// What a trim measured and left: the held bytes, and the unheld bytes
/// before and after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Trimmed {
    pub(crate) held: usize,
    pub(crate) before: usize,
    pub(crate) after: usize,
}

impl<K: Hash + Eq, V: Held> Kept<K, V> {
    /// Starts an update; returns its number.
    pub(crate) fn begin(&mut self) -> u64 {
        self.update += 1;
        self.update
    }

    /// The bytes the entries are estimated to hold.
    pub(crate) fn bytes(&self) -> usize {
        self.bytes
    }

    /// The bytes of the entries something outside the map holds: one
    /// pass, for tests.
    #[cfg(test)]
    pub(crate) fn held_bytes(&self) -> usize {
        (self.entries.values())
            .filter(|entry| entry.value.held())
            .map(|entry| entry.bytes)
            .sum()
    }

    /// The value kept by `key`, recorded as asked for this update.
    ///
    /// `key` may be the key's own type or one it borrows as: a text
    /// lookup asks by a borrowed key that copies nothing
    /// (`text_key_borrowed.rs`).
    pub(crate) fn asked<Q>(&mut self, key: &Q) -> Option<&V>
    where
        K: std::borrow::Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        let entry = self.entries.get_mut(key)?;
        entry.asked = self.update;
        Some(&entry.value)
    }

    /// Keeps `value`, estimated to hold `bytes`, by `key`.
    pub(crate) fn insert(&mut self, key: K, value: V, bytes: usize) {
        let asked = self.update;
        self.bytes += bytes;
        let entry = Entry {
            value,
            asked,
            bytes,
            kept_for: 0,
        };
        if let Some(old) = self.entries.insert(key, entry) {
            self.bytes -= old.bytes;
        }
    }

    /// The held bytes, and the droppable bytes (unheld, asked before
    /// `since`) by the update that last asked for them. A held entry, or
    /// one kept in this trim for a held entry of the other map, is
    /// stamped as asked by the last update at least, and `link` is given
    /// its value: kept parts never ask for what the paint holds, so once
    /// unheld it would be taken for the oldest. The last update, not this
    /// one: the paint holding it may be the last update's, which this
    /// update's paint replaces, so text it hides is not shielded from a
    /// trim of what this update did not ask for. A stamp is never
    /// lowered, so text this update asked for keeps it.
    fn measure(&mut self, since: u64, mut link: impl FnMut(&V)) -> (usize, BTreeMap<u64, usize>) {
        let (mut held, mut ages) = (0, BTreeMap::new());
        let in_use = self.update.saturating_sub(1);
        for entry in self.entries.values_mut() {
            if entry.value.held() || entry.kept_for == self.trim {
                entry.asked = entry.asked.max(in_use);
                held += entry.bytes;
                link(&entry.value);
            } else if entry.asked < since {
                *ages.entry(entry.asked).or_insert(0) += entry.bytes;
            }
        }
        (held, ages)
    }

    /// Starts a trim of this map.
    fn start_trim(&mut self) {
        self.trim += 1;
    }

    /// Marks the entry kept by `key` as kept for a held entry of the
    /// other map in this trim, if there is one.
    fn keep(&mut self, key: &K) {
        if let Some(entry) = self.entries.get_mut(key) {
            entry.kept_for = self.trim;
        }
    }

    /// Drops droppable entries asked before `cutoff`, and of those
    /// asked at `cutoff`, until `within` of their bytes are freed;
    /// returns what is left of `within`.
    fn drop_oldest(&mut self, since: u64, cutoff: u64, mut within: usize) -> usize {
        let mut freed = 0;
        self.entries.retain(|_, entry| {
            let held = entry.value.held() || entry.kept_for == self.trim;
            let droppable = entry.asked < since && !held;
            let goes = droppable && (entry.asked < cutoff || (entry.asked == cutoff && within > 0));
            if goes {
                if entry.asked == cutoff {
                    within = within.saturating_sub(entry.bytes);
                }
                freed += entry.bytes;
            }
            !goes
        });
        self.bytes -= freed;
        within
    }
}

/// Trims `first` and `second` as one: measures both (the entry of
/// `second` that `link` names for a held entry of `first` counting as
/// held, once), then
/// drops the oldest droppable entries of either, those asked before
/// `since` and held by nothing, until at most `target` unheld bytes are
/// left or none is droppable.
pub(crate) fn trim_pair<K1, V1, K2, V2>(
    first: &mut Kept<K1, V1>,
    second: &mut Kept<K2, V2>,
    since: u64,
    target: usize,
    link: impl Fn(&V1) -> Option<&K2>,
) -> Trimmed
where
    K1: Hash + Eq,
    V1: Held,
    K2: Hash + Eq,
    V2: Held,
{
    first.start_trim();
    second.start_trim();
    let (held_first, mut ages) = first.measure(since, |value| {
        if let Some(key) = link(value) {
            second.keep(key);
        }
    });
    let (held_second, ages_second) = second.measure(since, |_| {});
    for (age, bytes) in ages_second {
        *ages.entry(age).or_insert(0) += bytes;
    }
    let held = held_first + held_second;
    let before = first.bytes + second.bytes - held;
    if before > target {
        let (cutoff, within) = cutoff(&ages, before - target).unwrap_or((since, 0));
        let within = first.drop_oldest(since, cutoff, within);
        second.drop_oldest(since, cutoff, within);
    }
    let after = first.bytes + second.bytes - held;
    Trimmed {
        held,
        before,
        after,
    }
}

/// The update whose droppable bytes, added to every older update's,
/// first reach `excess`, and how many of its own that takes; None when
/// all of them together fall short.
fn cutoff(ages: &BTreeMap<u64, usize>, excess: usize) -> Option<(u64, usize)> {
    let mut need = excess;
    for (&age, &bytes) in ages {
        if bytes >= need {
            return Some((age, need));
        }
        need -= bytes;
    }
    None
}

#[cfg(test)]
#[path = "text_kept_tests.rs"]
mod tests;
