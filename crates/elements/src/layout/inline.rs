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
            },
        }
    }

    /// Appends a text node's text: each run of whitespace becomes one
    /// space, and none starts the run or follows another space.
    pub(crate) fn push_text(&mut self, text: &str) {
        // Room for the rest of it at the first character kept: the run
        // takes at most these bytes, and a text grown a character at a
        // time is moved as it grows. Not before, so that a text of
        // whitespace alone, which adds nothing, allocates nothing.
        let mut reserved = false;
        for (at, c) in text.char_indices() {
            if !is_collapsible(c) {
                if !reserved {
                    self.run.text.reserve(text.len() - at);
                    reserved = true;
                }
                self.run.text.push(c);
            } else if !self.run.text.is_empty() && !self.run.text.ends_with(' ') {
                self.run.text.push(' ');
            }
        }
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
fn is_collapsible(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}')
}

#[cfg(test)]
#[path = "inline_tests.rs"]
mod tests;
