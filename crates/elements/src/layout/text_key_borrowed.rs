//! Text keys read without being built: a lookup in the text cache
//! (`text_cache.rs`) is made by a run as it stands, and an owned key,
//! which copies the run's text, is built only to keep a new entry. Most
//! lookups are hits: an update that changes nothing in a run asks for
//! its layout again by the same parts.
//!
//! The map holds owned keys and is asked through `dyn ShapeLike` and
//! `dyn KeyLike`, which an owned key and a borrowed one both are. Both
//! take their hash from one function (`shape_hash`, `key_hash`) and
//! compare every part, so a borrowed lookup finds an entry exactly when
//! an owned key built from the same run would.

use std::borrow::Borrow;
use std::hash::{Hash, Hasher};

use super::{InlineRun, Key, ShapeKey, SpanKey, StyleKey, key_hash, shape_hash};

/// What a run is shaped by, read from an owned key or from the run.
pub(crate) trait ShapeLike {
    fn hash(&self) -> u64;
    fn text(&self) -> &str;
    fn style(&self) -> StyleKey;
    fn visible(&self) -> bool;
    fn spans(&self) -> usize;
    fn span(&self, at: usize) -> SpanKey;
    fn scale(&self) -> u32;
}

/// What a layout is kept by, read from an owned key or a borrowed one.
pub(crate) trait KeyLike {
    fn hash(&self) -> u64;
    fn shape(&self) -> &dyn ShapeLike;
    fn width(&self) -> Option<u32>;
}

/// A run's shape key, borrowed from the run.
pub(crate) struct ShapeRef<'a> {
    run: &'a InlineRun,
    scale: u32,
    hash: u64,
}

/// A layout key over a borrowed shape key.
pub(crate) struct KeyRef<'a> {
    shape: &'a ShapeRef<'a>,
    width: Option<u32>,
    hash: u64,
}

impl<'a> ShapeRef<'a> {
    pub(crate) fn of(run: &'a InlineRun, scale: f32) -> Self {
        let scale = scale.to_bits();
        let style = StyleKey::of(&run.style);
        let spans = run.spans.iter().map(SpanKey::of);
        let hash = shape_hash(&run.text, &style, run.visible, spans, scale);
        Self { run, scale, hash }
    }
}

impl<'a> KeyRef<'a> {
    /// The layout of what `shape` keys, at `width`.
    pub(crate) fn at(shape: &'a ShapeRef<'a>, width: Option<f32>) -> Self {
        let width = width.map(f32::to_bits);
        let hash = key_hash(shape.hash, width);
        Self { shape, width, hash }
    }
}

impl ShapeLike for ShapeRef<'_> {
    fn hash(&self) -> u64 {
        self.hash
    }
    fn text(&self) -> &str {
        &self.run.text
    }
    fn style(&self) -> StyleKey {
        StyleKey::of(&self.run.style)
    }
    fn visible(&self) -> bool {
        self.run.visible
    }
    fn spans(&self) -> usize {
        self.run.spans.len()
    }
    fn span(&self, at: usize) -> SpanKey {
        SpanKey::of(&self.run.spans[at])
    }
    fn scale(&self) -> u32 {
        self.scale
    }
}

impl ShapeLike for ShapeKey {
    fn hash(&self) -> u64 {
        self.hash
    }
    fn text(&self) -> &str {
        &self.parts.text
    }
    fn style(&self) -> StyleKey {
        self.parts.style.clone()
    }
    fn visible(&self) -> bool {
        self.parts.visible
    }
    fn spans(&self) -> usize {
        self.parts.spans.len()
    }
    fn span(&self, at: usize) -> SpanKey {
        self.parts.spans[at].clone()
    }
    fn scale(&self) -> u32 {
        self.parts.scale
    }
}

impl KeyLike for KeyRef<'_> {
    fn hash(&self) -> u64 {
        self.hash
    }
    fn shape(&self) -> &dyn ShapeLike {
        self.shape
    }
    fn width(&self) -> Option<u32> {
        self.width
    }
}

impl KeyLike for Key {
    fn hash(&self) -> u64 {
        self.hash
    }
    fn shape(&self) -> &dyn ShapeLike {
        &self.parts.0
    }
    fn width(&self) -> Option<u32> {
        self.parts.1
    }
}

impl PartialEq for dyn ShapeLike + '_ {
    fn eq(&self, other: &Self) -> bool {
        self.hash() == other.hash()
            && self.scale() == other.scale()
            && self.visible() == other.visible()
            && self.text() == other.text()
            && self.style() == other.style()
            && self.spans() == other.spans()
            && (0..self.spans()).all(|at| self.span(at) == other.span(at))
    }
}

impl Eq for dyn ShapeLike + '_ {}

impl Hash for dyn ShapeLike + '_ {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u64(ShapeLike::hash(self));
    }
}

impl PartialEq for dyn KeyLike + '_ {
    fn eq(&self, other: &Self) -> bool {
        KeyLike::hash(self) == KeyLike::hash(other)
            && self.width() == other.width()
            && self.shape() == other.shape()
    }
}

impl Eq for dyn KeyLike + '_ {}

impl Hash for dyn KeyLike + '_ {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u64(KeyLike::hash(self));
    }
}

impl<'a> Borrow<dyn ShapeLike + 'a> for ShapeKey {
    fn borrow(&self) -> &(dyn ShapeLike + 'a) {
        self
    }
}

impl<'a> Borrow<dyn KeyLike + 'a> for Key {
    fn borrow(&self) -> &(dyn KeyLike + 'a) {
        self
    }
}
