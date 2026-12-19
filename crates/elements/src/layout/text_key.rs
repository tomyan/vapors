//! What the text cache (`text_cache.rs`) keeps a layout by.

use std::hash::{BuildHasher, Hash, Hasher};
use std::mem::{Discriminant, discriminant};
use std::rc::Rc;

use rustc_hash::FxBuildHasher;
use vapors_text::{Align, LineHeight};

use super::inline::{InlineRun, InlineSpan};
use crate::style::{Face, TextStyle};

/// What a value is kept by: its parts with their hash, made once with
/// the key so a lookup or `touch` does not hash the text and spans
/// again. Eq compares the hashes, then the parts.
#[derive(Clone)]
pub(crate) struct Hashed<P> {
    hash: u64,
    parts: P,
}

/// What a run is shaped by: its text, styles and visibility, span
/// positions relative to the run, and the scale, every float by its
/// bits. Not the node that holds it: shaping never reads it, so equal
/// runs in different nodes share one shaping.
pub(crate) type ShapeKey = Hashed<ShapeParts>;

/// What a layout is kept by: what its run is shaped by, and the width.
/// The shape key is held by `Rc`. The layout whose build shaped the run
/// shares its key with the shapings map (`text_cache.rs`), so its entry
/// marks its shaping asked by pointer, comparing no parts; any other
/// layout of that shaping holds a key of its own and is compared by
/// parts.
pub(crate) type Key = Hashed<(Rc<ShapeKey>, Option<u32>)>;

/// A shape key's parts. Eq compares the parts `shape_hash` hashes, every
/// float by its bits, so equal parts hash alike (a NaN equals itself
/// here).
#[derive(Clone)]
pub(crate) struct ShapeParts {
    text: String,
    style: StyleKey,
    visible: bool,
    spans: Vec<SpanKey>,
    scale: u32,
}

#[derive(Clone, Hash, PartialEq, Eq)]
pub(crate) struct SpanKey {
    range: std::ops::Range<usize>,
    visible: bool,
    style: StyleKey,
}

#[derive(Clone, Hash, PartialEq, Eq)]
pub(crate) struct StyleKey {
    face: Discriminant<Face>,
    /// Size, weight and letter spacing.
    numbers: [u32; 3],
    /// Which kind of line height, and its number.
    line_height: (u8, u32),
    color: [u32; 4],
    italic: bool,
    align: Discriminant<Align>,
}

/// The hash of a shape key with these parts. An owned key and a
/// borrowed one (`text_key_borrowed.rs`) both take theirs from here, so
/// a lookup by either finds what the other keeps.
fn shape_hash(
    text: &str,
    style: &StyleKey,
    visible: bool,
    spans: impl ExactSizeIterator<Item = SpanKey>,
    scale: u32,
) -> u64 {
    let mut state = FxBuildHasher.build_hasher();
    text.hash(&mut state);
    style.hash(&mut state);
    visible.hash(&mut state);
    spans.len().hash(&mut state);
    for span in spans {
        span.hash(&mut state);
    }
    scale.hash(&mut state);
    state.finish()
}

/// `run`'s shape hash at `scale`: noted with the run at its first
/// lookup and read from there after (`ShapeHash`). In a debug build the
/// note is held to a fresh hash every time, so a run changed after its
/// first lookup panics here and is not looked up by a stale hash.
pub(super) fn run_hash(run: &InlineRun, scale: u32) -> u64 {
    let fresh = || {
        let style = StyleKey::of(&run.style);
        let spans = run.spans.iter().map(SpanKey::of);
        shape_hash(&run.text, &style, run.visible, spans, scale)
    };
    let noted = run.hashed.at(scale, || {
        #[cfg(test)]
        HASHED.with(|hashed| hashed.set(hashed.get() + 1));
        fresh()
    });
    debug_assert!(
        noted == fresh(),
        "the run {:?} was changed after its shape hash was noted",
        run.text
    );
    noted
}

#[cfg(test)]
thread_local! {
    /// How many runs' shape hashes this thread has computed to note.
    static HASHED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many shape hashes this thread has computed to note with a run,
/// for tests of the lookups that must compute none.
#[cfg(test)]
pub(crate) fn hashes_noted() -> usize {
    HASHED.with(std::cell::Cell::get)
}

/// The hash of a layout key: its shape key's hash and the width.
fn key_hash(shape: u64, width: Option<u32>) -> u64 {
    FxBuildHasher.hash_one((shape, width))
}

#[cfg(test)]
thread_local! {
    /// How many owned shape keys this thread has built.
    static OWNED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
thread_local! {
    /// How many times this thread has compared two shape keys' parts.
    static COMPARED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Counts one comparison of two shape keys' parts.
fn note_compared() {
    #[cfg(test)]
    COMPARED.with(|compared| compared.set(compared.get() + 1));
}

/// How many times this thread has compared two shape keys' parts, for
/// tests of the lookups that must compare none.
#[cfg(test)]
pub(crate) fn shapes_compared() -> usize {
    COMPARED.with(std::cell::Cell::get)
}

/// How many owned shape keys this thread has built, for tests of the
/// lookups that must build none.
#[cfg(test)]
pub(crate) fn owned_keys_built() -> usize {
    OWNED.with(std::cell::Cell::get)
}

impl Key {
    pub(crate) fn of(run: &InlineRun, width: Option<f32>, scale: f32) -> Self {
        Self::at(Rc::new(ShapeKey::of(run, scale)), width)
    }

    /// The layout of what `shape` keys, at `width`.
    pub(crate) fn at(shape: Rc<ShapeKey>, width: Option<f32>) -> Self {
        let width = width.map(f32::to_bits);
        Self {
            hash: key_hash(shape.hash, width),
            parts: (shape, width),
        }
    }

    /// What this layout's run is shaped by.
    pub(crate) fn shape(&self) -> &Rc<ShapeKey> {
        &self.parts.0
    }
}

impl ShapeKey {
    pub(super) fn fingerprint(&self) -> u64 {
        self.hash
    }

    pub(crate) fn of(run: &InlineRun, scale: f32) -> Self {
        #[cfg(test)]
        OWNED.with(|built| built.set(built.get() + 1));
        let style = StyleKey::of(&run.style);
        let spans = run.spans.iter().map(SpanKey::of);
        let scale = scale.to_bits();
        Self {
            hash: run_hash(run, scale),
            parts: ShapeParts {
                text: run.text.clone(),
                style,
                visible: run.visible,
                spans: spans.collect(),
                scale,
            },
        }
    }
}

impl<P: PartialEq> PartialEq for Hashed<P> {
    fn eq(&self, other: &Self) -> bool {
        self.hash == other.hash && self.parts == other.parts
    }
}

impl PartialEq for ShapeParts {
    fn eq(&self, other: &Self) -> bool {
        note_compared();
        // every field named, so a new one fails to compile until compared
        let Self {
            text,
            style,
            visible,
            spans,
            scale,
        } = self;
        *text == other.text
            && *style == other.style
            && *visible == other.visible
            && *spans == other.spans
            && *scale == other.scale
    }
}

impl Eq for ShapeParts {}

impl<P: Eq> Eq for Hashed<P> {}

impl<P> Hash for Hashed<P> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u64(self.hash);
    }
}

impl SpanKey {
    fn of(span: &InlineSpan) -> Self {
        Self {
            range: span.range.clone(),
            visible: span.visible,
            style: StyleKey::of(&span.style),
        }
    }
}

impl StyleKey {
    pub(super) fn of(style: &TextStyle) -> Self {
        let line_height = match style.line_height {
            LineHeight::Normal => (0, 0),
            LineHeight::FontSizeRelative(v) => (1, v.to_bits()),
            LineHeight::Px(v) => (2, v.to_bits()),
        };
        Self {
            face: discriminant(&style.face),
            numbers: [style.size, style.weight, style.letter_spacing].map(f32::to_bits),
            line_height,
            color: [style.color.r, style.color.g, style.color.b, style.color.a].map(f32::to_bits),
            italic: style.italic,
            align: discriminant(&style.align),
        }
    }
}

#[path = "text_key_borrowed.rs"]
mod borrowed;
#[cfg(test)]
pub(crate) use borrowed::ShapeLike;
pub(crate) use borrowed::{KeyLike, KeyRef, ShapeRef};

#[cfg(test)]
#[path = "text_key_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "text_key_borrowed_tests.rs"]
mod borrowed_tests;
