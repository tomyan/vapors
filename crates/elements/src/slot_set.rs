//! A set of box slots as bits, kept between updates so that its cost in
//! an update follows the slots it is given, not the slots there are:
//! inserting is O(1), and clearing or draining touches only the words
//! the slots inserted since the last clear set. It holds one bit a slot
//! (about 37 KB at 300,000 slots), so it grows by doubling and is not a
//! `SlotList` (`slot_list.rs`), whose lists hold an entry a slot.

/// Box slots, each held once.
#[derive(Debug, Default)]
pub(crate) struct SlotSet {
    words: Vec<u64>,
    /// The words that hold a set bit, each once: what a clear zeroes.
    touched: Vec<usize>,
}

impl SlotSet {
    /// Holds `slot`, a box slot (the set grows to hold the largest given);
    /// whether it was not held before.
    pub(crate) fn insert(&mut self, slot: usize) -> bool {
        let (word, bit) = (slot / 64, 1u64 << (slot % 64));
        if word >= self.words.len() {
            self.words.resize(word + 1, 0);
        }
        let held = self.words[word];
        if held & bit != 0 {
            return false;
        }
        if held == 0 {
            self.touched.push(word);
        }
        self.words[word] = held | bit;
        true
    }

    /// Whether it holds no slot.
    pub(crate) fn is_empty(&self) -> bool {
        self.touched.is_empty()
    }

    /// Holds nothing again.
    pub(crate) fn clear(&mut self) {
        for word in self.touched.drain(..) {
            self.words[word] = 0;
        }
    }

    /// Appends the slots held to `out` in ascending order, and holds
    /// nothing again: the touched words are sorted, not the slots.
    pub(crate) fn drain_sorted(&mut self, out: &mut Vec<usize>) {
        self.touched.sort_unstable();
        for &word in &self.touched {
            let mut bits = self.words[word];
            while bits != 0 {
                out.push(word * 64 + bits.trailing_zeros() as usize);
                bits &= bits - 1;
            }
        }
        self.clear();
    }
}

#[cfg(test)]
#[path = "slot_set_tests.rs"]
mod tests;
