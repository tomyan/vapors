//! An inline run: the text of a block's consecutive inline content
//! (text nodes and `display: inline` elements, nested), collapsed as
//! `white-space: normal` collapses it across element boundaries, with
//! each inline element's byte range and style. Taffy lays a run out as
//! one anonymous block (CSS 2 section 9.2.1.1).

use std::ops::Range;

use vapors_dom::NodeId;

use crate::style::TextStyle;

/// One inline element's part of a run.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct InlineSpan {
    pub(crate) node: NodeId,
    /// Bytes of the run's text inside the element, its descendants'
    /// included.
    pub(crate) range: Range<usize>,
    pub(crate) style: TextStyle,
    /// `visibility: visible`.
    pub(crate) visible: bool,
}

/// A run's text, the block's text style and visibility, and its inline
/// elements outermost first, so an inner one's style applies over an
/// outer one's.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct InlineRun {
    pub(crate) text: String,
    pub(crate) style: TextStyle,
    pub(crate) visible: bool,
    pub(crate) spans: Vec<InlineSpan>,
    /// The hash its text cache keys take (`text_key.rs`), kept from the
    /// first lookup: a run is asked for by every measure and paint, and
    /// hashing its text each time was most of a lookup that hits.
    pub(crate) hashed: ShapeHash,
}

/// A run's shape hash at one scale, once it has been asked for. It is a
/// note about the run, not part of it: two runs are equal whatever they
/// have noted, and a run changed after it noted a hash is refused in
/// debug builds (`text_key.rs`), since it would be looked up by the hash
/// of what it held before. A release build does not check: such a run
/// would miss the cache and add an entry, never take another run's
/// layout, since a key compares its parts as well as its hash
/// (`Hashed::eq`). Nothing changes a run once `Collector::finish` has
/// made it.
#[derive(Clone, Debug, Default)]
pub(crate) struct ShapeHash(std::cell::Cell<Option<(u32, u64)>>);

impl PartialEq for ShapeHash {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl ShapeHash {
    /// The hash noted for `scale`, or `hash()`, which is then noted.
    pub(crate) fn at(&self, scale: u32, hash: impl FnOnce() -> u64) -> u64 {
        match self.0.get() {
            Some((noted, held)) if noted == scale => held,
            _ => {
                let fresh = hash();
                self.0.set(Some((scale, fresh)));
                fresh
            }
        }
    }
}

impl InlineRun {
    /// Whether the running x only grows along a line: no letter
    /// spacing, the run's or a span's, is negative or NaN. A negative
    /// one can take x back, so a position mid-line can pass a width the
    /// whole line ends under.
    pub(crate) fn advances_forward(&self) -> bool {
        let forward = |style: &TextStyle| style.letter_spacing >= 0.0;
        forward(&self.style) && self.spans.iter().all(|span| forward(&span.style))
    }
}

/// Builds a run piece by piece.
pub(crate) struct Collector {
    run: InlineRun,
}

impl Collector {
    pub(crate) fn new(style: TextStyle, visible: bool) -> Self {
        Self {
            run: InlineRun {
                text: String::new(),
                style,
                visible,
                spans: Vec::new(),
                hashed: ShapeHash::default(),
            },
        }
    }

    /// Appends a text node's text: each run of whitespace becomes one
    /// space, and none starts the run or follows another space.
    pub(crate) fn push_text(&mut self, text: &str) {
        // Room for exactly what is kept, counted first: a text grown a
        // character at a time is moved as it grows, and room for the
        // whole input would be held for whitespace that is dropped.
        let blank = self.run.text.is_empty() || self.run.text.ends_with(' ');
        self.run.text.reserve(room(text, blank));
        self.run.text.extend(kept(text, blank));
    }

    /// Opens an inline element; returns where its bytes start, for
    /// [`Collector::close`].
    pub(crate) fn open(&mut self) -> usize {
        self.run.spans.len()
    }

    /// Records the element opened at `slot`, holding the bytes from
    /// `start` to here.
    pub(crate) fn close(&mut self, slot: usize, span: InlineSpan) {
        self.run.spans.insert(slot, span);
    }

    /// Where the next byte will go.
    pub(crate) fn position(&self) -> usize {
        self.run.text.len()
    }

    /// The run, its trailing space removed and its ranges kept inside
    /// the text; `None` when it holds no text.
    pub(crate) fn finish(mut self) -> Option<InlineRun> {
        if self.run.text.ends_with(' ') {
            self.run.text.pop();
        }
        if self.run.text.is_empty() {
            return None;
        }
        let end = self.run.text.len();
        for span in &mut self.run.spans {
            span.range = span.range.start.min(end)..span.range.end.min(end);
        }
        Some(self.run)
    }
}

/// White space `white-space: normal` collapses; a no-break space is
/// not one of these.
/// The bytes `text` adds to a run that is `blank` or not: what
/// `push_text` reserves before it appends.
fn room(text: &str, blank: bool) -> usize {
    kept(text, blank).map(char::len_utf8).sum()
}

/// The characters of `text` a run keeps: each run of whitespace as one
/// space, and no space where the run is `blank` (it holds nothing yet,
/// or ends with a space).
fn kept(text: &str, mut blank: bool) -> impl Iterator<Item = char> + '_ {
    text.chars().filter_map(move |c| {
        if !is_collapsible(c) {
            blank = false;
            Some(c)
        } else if blank {
            None
        } else {
            blank = true;
            Some(' ')
        }
    })
}

fn is_collapsible(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}')
}

#[cfg(test)]
#[path = "inline_tests.rs"]
mod tests;
