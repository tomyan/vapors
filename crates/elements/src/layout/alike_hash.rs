//! What a subtree is looked up by (`alike.rs`): a hash of its boxes'
//! shape, text styles and set widths, read cheaply, which picks the
//! subtrees it is compared with and decides nothing more.

use std::hash::{Hash, Hasher};

use rustc_hash::{FxHashMap, FxHasher};

use super::alike::MOST_BOXES;
use super::boxes::{Content, LayoutBox};
use super::text_key::{StyleKey, run_hash};
use super::tree::BoxTree;

/// A run's unbroken width and height, as bits.
pub(crate) type Measure = (u32, u32);

/// What a run's hash takes in place of its string (`hash_box`).
#[derive(Hash)]
pub(super) enum Told {
    Length(usize),
    Measure(Measure),
}

impl BoxTree<'_> {
    /// The slots of the subtree at `top`, put in `slots`, and their
    /// hash; none for one of more than [`MOST_BOXES`].
    pub(super) fn subtree(
        &mut self,
        top: usize,
        slots: &mut Vec<usize>,
        mut measures: Option<&mut FxHashMap<usize, Measure>>,
    ) -> Option<u64> {
        slots.clear();
        slots.push(top);
        let mut hasher = FxHasher::default();
        let (mut at, mut regions) = (0, false);
        while let Some(&slot) = slots.get(at) {
            if slots.len() + self.boxes[slot].children.len() > MOST_BOXES {
                return None;
            }
            let measure = measures
                .as_deref_mut()
                .and_then(|kept| self.unbroken(slot, kept));
            let node = &self.boxes[slot];
            hash_box(node, self.scale, measure, &mut hasher);
            slots.extend_from_slice(&node.children);
            regions |= node.region;
            at += 1;
        }
        if regions {
            self.hash_regions(slots, &mut hasher);
        }
        Some(hasher.finish())
    }

    /// Adds each region root's lookup hash among `slots` to `hasher`.
    // Apart from `subtree`'s loop, which every box hashed passes: with
    // the evaluator's call in it the loop cost 13 instructions a box
    // more on pages with no region (E674, cg14).
    #[inline(never)]
    fn hash_regions(&mut self, slots: &[usize], hasher: &mut FxHasher) {
        for &slot in slots {
            let node = &self.boxes[slot];
            let root = match (node.region, &node.content) {
                (true, &Content::Element(root)) => root,
                _ => continue,
            };
            self.region_lookup_hash(root).hash(hasher);
        }
    }
}

/// What tells subtrees apart most often, cheaply: the shape, the text's
/// style, and the width set. A run without inline elements is hashed
/// without its string, which `answers_as` compares by measure
/// (`alike_text.rs`): by its unbroken `measure` in a bulk lookup
/// (`Alike::in_bulk`), where a list's cells of one shape measure to many
/// widths, each width then a likeness of its own; otherwise by its
/// string's length, as runs of other lengths rarely measure the same. One with inline
/// elements is hashed by its string, as such runs share only when
/// equal. `answers_as` compares the rest.
fn hash_box(node: &LayoutBox, scale: f32, measure: Option<Measure>, hasher: &mut FxHasher) {
    node.children.len().hash(hasher);
    if let Content::Text(run) = &node.content {
        if run.spans.is_empty() {
            let told = measure.map_or(Told::Length(run.text.len()), Told::Measure);
            return (StyleKey::of(&run.style), run.visible, told).hash(hasher);
        }
        return run_hash(run, scale.to_bits()).hash(hasher);
    }
    let width = node.style.size.width.into_raw();
    (width.tag(), width.value().to_bits()).hash(hasher);
}
