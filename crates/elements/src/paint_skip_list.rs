//! The boxes the paints up to now left unpainted (`paint_skip.rs`), by
//! their lane and row: what a later paint reads to find those near, and
//! what tells a slot left unpainted from one whose part is missing.

use rustc_hash::FxHashMap;

use crate::slot_list::SlotList;

/// A box to list: its slot, the lane row it is in and that row's lane.
#[derive(Clone, Copy)]
pub(crate) struct Left {
    pub(crate) lane: usize,
    pub(crate) row: usize,
    pub(crate) slot: usize,
    /// It is a text box.
    pub(crate) text: bool,
}

struct Row {
    lane: usize,
    /// Its boxes' slots; one is still unpainted when `left` says so.
    slots: Vec<usize>,
}

#[derive(Default)]
pub(crate) struct Unpainted {
    rows: FxHashMap<usize, Row>,
    /// How many rows of each lane are listed; no lane with none.
    lanes: FxHashMap<usize, usize>,
    /// Each slot's box, while it is left unpainted. Empty until one is.
    left: SlotList<Option<Left>>,
    texts: usize,
}

impl Unpainted {
    pub(crate) fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// Whether box `slot` is left unpainted.
    pub(crate) fn holds(&self, slot: usize) -> bool {
        self.left(slot).is_some()
    }

    fn left(&self, slot: usize) -> Option<Left> {
        self.left.get(slot).copied().flatten()
    }

    /// Every box left unpainted.
    pub(crate) fn boxes(&self) -> impl Iterator<Item = Left> + '_ {
        self.left.iter().copied().flatten()
    }

    /// How many text boxes are left unpainted: their layouts are counted
    /// with the painted ones' when the text cache is swept (`update.rs`).
    pub(crate) fn texts(&self) -> usize {
        self.texts
    }

    /// The lanes with a row listed.
    pub(crate) fn lanes(&self) -> Vec<usize> {
        self.lanes.keys().copied().collect()
    }

    /// The rows of `lane` listed.
    pub(crate) fn rows_of(&self, lane: usize) -> Vec<usize> {
        let rows = self.rows.iter().filter(|(_, row)| row.lane == lane);
        rows.map(|(&row, _)| row).collect()
    }

    /// Lists `found`, of a page of `len` slots.
    pub(crate) fn list(&mut self, found: &[Left], len: usize) {
        if found.is_empty() {
            return;
        }
        self.left.resize(len.max(self.left.len()), None);
        for of_row in found.chunk_by(|a, b| a.row == b.row) {
            self.list_row(of_row);
        }
    }

    /// Lists the boxes `of_row`, all of one row, each once.
    fn list_row(&mut self, of_row: &[Left]) {
        let Left { lane, row, .. } = of_row[0];
        let mut slots = self.unlist(row);
        let is_new = slots.is_empty();
        slots.extend(of_row.iter().map(|left| left.slot));
        if !is_new {
            slots.sort_unstable();
            slots.dedup();
        }
        self.rows.insert(row, Row { lane, slots });
        *self.lanes.entry(lane).or_default() += 1;
        for &left in of_row {
            self.clear(left.slot);
            self.left[left.slot] = Some(left);
            self.texts += usize::from(left.text);
        }
    }

    /// Takes row `row` off the list; its boxes still unpainted, which are
    /// then no longer held to be.
    pub(crate) fn take_row(&mut self, row: usize) -> Vec<usize> {
        let mut slots = self.unlist(row);
        slots.retain(|&slot| {
            let of_row = self.left(slot).is_some_and(|left| left.row == row);
            if of_row {
                self.clear(slot);
            }
            of_row
        });
        slots
    }

    /// Takes row `row` out of `rows` and its lane's count; its slots.
    fn unlist(&mut self, row: usize) -> Vec<usize> {
        let Some(Row { lane, slots }) = self.rows.remove(&row) else {
            return Vec::new();
        };
        let count = self.lanes.get_mut(&lane).expect("a listed row's lane");
        *count -= 1;
        if *count == 0 {
            self.lanes.remove(&lane);
        }
        slots
    }

    /// Box `slot` is painted, or asked about again: it is not held to be
    /// left unpainted.
    pub(crate) fn clear(&mut self, slot: usize) {
        if let Some(left) = self.left.get_mut(slot).and_then(Option::take) {
            self.texts -= usize::from(left.text);
        }
    }

    /// Slot `slot` is freed, and with it the row it framed if any.
    pub(crate) fn freed(&mut self, slot: usize) {
        self.take_row(slot);
        self.clear(slot);
    }

    /// The lane `row` is listed under, and whether `slot` is listed in it.
    pub(crate) fn lists(&self, row: usize, slot: usize) -> Option<(usize, bool)> {
        let listed = self.rows.get(&row)?;
        Some((listed.lane, listed.slots.contains(&slot)))
    }

    #[cfg(test)]
    pub(crate) fn longest_row(&self) -> usize {
        let lengths = self.rows.values().map(|row| row.slots.len());
        lengths.max().unwrap_or(0)
    }

    #[cfg(test)]
    pub(crate) fn slot_lists(&self) -> Vec<(&'static str, usize, usize)> {
        vec![self.left.named("unpainted.left")]
    }
}

#[cfg(test)]
#[path = "paint_skip_list_tests.rs"]
mod tests;
