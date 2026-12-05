//! How many layouts a paragraph in normal flow builds when its text
//! changes. One its block's width wraps is laid out once, at that
//! width: its fit-content width is the width, known without a layout
//! at its unbroken width. With a negative letter spacing the wrap does
//! not tell that, and it is also laid out unbroken; on one line it is
//! not.

use crate::support;

use std::{cell::RefCell, rc::Rc};
use support::oracle::assert_matches_full;
use support::{document, element, text};
use vapors_dom::Dom;
use vapors_elements::Viewport;

const CSS: &str = ".column { width: 200px; } .tight { letter-spacing: -1px; }";

const VIEW: Viewport = Viewport {
    width: 640.0,
    height: 400.0,
    scale: 1.0,
};

/// What one wrapped paragraph in a 200 px block builds when its text
/// changes: one layout, at 200 px. Its block gives it that width alone
/// (`width` is set, so the block is not sized from its content), and
/// `measure_text` answers the width for wrapped text without laying
/// the text out unbroken, which would be a second layout.
const WRAPPED_PARAGRAPH_LAYOUTS: usize = 1;

/// With a negative letter spacing: that layout and the unbroken one.
/// A line of such text can pass the width and end under it, so the
/// wrap does not tell that the unbroken text is wider, and
/// `measure_text` lays it out unbroken to learn its fit-content width.
const TIGHT_PARAGRAPH_LAYOUTS: usize = 2;

const WRAPPED: [&str; 2] = [
    "one two three four five six seven eight nine ten",
    "ten nine eight seven six five four three two one zero",
];

/// A document holding one paragraph of `class` reading `texts[0]`, and
/// then `texts[1]`.
fn retexted(class: &str, texts: [&str; 2]) -> vapors_elements::Document {
    let mut doc = document();
    doc.add_stylesheet("column.css", CSS).expect("parses");
    let body = doc.body();
    let column = element(&mut doc, body, "div", class);
    let words = text(&mut doc, column, texts[0]);
    doc.update(VIEW).expect("updates");
    doc.set_text(words, texts[1]);
    doc.update(VIEW).expect("updates");
    doc
}

#[test]
fn a_wrapped_paragraph_whose_text_changes_is_laid_out_at_its_width_only() {
    // Given, When
    let doc = retexted("column", WRAPPED);

    // Then
    assert_eq!(doc.text_layouts_built(), WRAPPED_PARAGRAPH_LAYOUTS);
    assert_matches_full(&Rc::new(RefCell::new(doc)), VIEW, "after the words change");
}

#[test]
fn a_wrapped_paragraph_with_negative_spacing_is_also_laid_out_unbroken() {
    // Given, When
    let doc = retexted("column tight", WRAPPED);

    // Then
    assert_eq!(doc.text_layouts_built(), TIGHT_PARAGRAPH_LAYOUTS);
    assert_matches_full(&Rc::new(RefCell::new(doc)), VIEW, "after the words change");
}

#[test]
fn a_one_line_paragraph_with_negative_spacing_is_laid_out_at_its_width_only() {
    // Given, When
    let doc = retexted("column tight", ["one two", "two one"]);

    // Then: on one line its width is its own; nothing asks for more
    assert_eq!(doc.text_layouts_built(), WRAPPED_PARAGRAPH_LAYOUTS);
    assert_matches_full(&Rc::new(RefCell::new(doc)), VIEW, "after the words change");
}
