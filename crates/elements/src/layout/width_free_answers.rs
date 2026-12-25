//! The width-free answers one box holds (`LayoutBox::width_free_answers`):
//! one final layout and `SIZE_SLOTS` sizes, told apart as Taffy's cache
//! tells its entries apart (taffy cache.rs `CacheKey`, `CacheMode`), less
//! the parent size the width-free key drops. A full Taffy cache here
//! held nine size entries and raised live bytes 4.5% on a 3,000-row
//! orders page; an answer not held falls through to the exact cache.

use taffy::{
    AvailableSpace, CollapsibleMarginSet, LayoutInput, LayoutOutput, Line, RequestedAxis, RunMode,
    Size, SizingMode,
};

/// The most size answers held. A miss only falls through to the exact
/// cache, so the number trades hits for bytes, never correctness.
const SIZE_SLOTS: usize = 2;

/// One axis of an ask: the known dimension when there is one, else the
/// space offered (Taffy's `mixed_cache_key`). Min-content and an
/// infinite definite width stay apart, which Taffy's bits do not.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Side {
    Known(f32),
    Definite(f32),
    MinContent,
    MaxContent,
}

impl Side {
    fn of(known: Option<f32>, space: AvailableSpace) -> Self {
        match (known, space) {
            (Some(known), _) => Self::Known(known),
            (None, AvailableSpace::Definite(space)) => Self::Definite(space),
            (None, AvailableSpace::MinContent) => Self::MinContent,
            (None, AvailableSpace::MaxContent) => Self::MaxContent,
        }
    }
}

/// What an ask under the width-free key is told apart by.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Key {
    width: Side,
    height: Side,
    /// Taffy's `known_dimensions_are_definite`, true where unknown.
    definite: Size<bool>,
    axis: RequestedAxis,
    sizing: SizingMode,
    collapsible: Line<bool>,
}

impl Key {
    fn of(input: &LayoutInput) -> Self {
        let known = input.known_dimensions;
        Self {
            width: Side::of(known.width, input.available_space.width),
            height: Side::of(known.height, input.available_space.height),
            definite: input
                .known_dimensions_are_definite
                .zip_map(known, |definite, known| definite || known.is_none()),
            axis: input.axis,
            sizing: input.sizing_mode,
            collapsible: input.vertical_margins_are_collapsible,
        }
    }

    /// Whether a size stored under `self` answers an ask under `asked`:
    /// one measured on both axes answers either.
    fn sizes(&self, asked: &Self) -> bool {
        let both = self.axis == RequestedAxis::Both;
        Self {
            axis: asked.axis,
            ..*self
        } == *asked
            && (both || self.axis == asked.axis)
    }
}

/// One box's width-free answers, read and written under the width-free
/// key (`width_free::key`).
#[derive(Clone, Debug, Default)]
pub(crate) struct WidthFreeAnswers {
    layout: Option<(Key, LayoutOutput)>,
    sizes: [Option<(Key, Size<f32>)>; SIZE_SLOTS],
    next_size: usize,
}

impl WidthFreeAnswers {
    /// The answer held for `input`; none for an ask Taffy's cache keys
    /// apart from the one stored (one kept across a mode change, which
    /// Taffy's cache clears, answers as the box would again).
    pub(crate) fn get(&self, input: &LayoutInput) -> Option<LayoutOutput> {
        let key = Key::of(input);
        match input.run_mode {
            RunMode::PerformLayout => self
                .layout
                .as_ref()
                .filter(|(at, _)| *at == key)
                .map(|(_, out)| out.clone()),
            RunMode::ComputeSize => self
                .sizes
                .iter()
                .flatten()
                .find(|(at, _)| at.sizes(&key))
                .map(|(_, size)| LayoutOutput::from_outer_size(*size)),
            RunMode::PerformHiddenLayout => None,
        }
    }

    /// Holds `output` for `input`. A size whose margins collapse is not
    /// held, as Taffy's cache holds none (its answer reads them).
    pub(crate) fn store(&mut self, input: &LayoutInput, output: &LayoutOutput) {
        let key = Key::of(input);
        match input.run_mode {
            RunMode::PerformLayout => self.layout = Some((key, output.clone())),
            RunMode::ComputeSize if collapses(output) => {}
            RunMode::ComputeSize => self.store_size(key, output.size),
            RunMode::PerformHiddenLayout => {}
        }
    }

    /// Holds `size` under `key` in its slot, else in the oldest.
    fn store_size(&mut self, key: Key, size: Size<f32>) {
        let held = self
            .sizes
            .iter()
            .position(|slot| slot.is_some_and(|(at, _)| at == key));
        let slot = held.unwrap_or_else(|| {
            let oldest = self.next_size;
            self.next_size = (oldest + 1) % SIZE_SLOTS;
            oldest
        });
        self.sizes[slot] = Some((key, size));
    }
}

/// Whether `output`'s margins collapse with its parent's.
fn collapses(output: &LayoutOutput) -> bool {
    output.margins_can_collapse_through
        || output.top_margin != CollapsibleMarginSet::ZERO
        || output.bottom_margin != CollapsibleMarginSet::ZERO
}
