//! A paragraph in normal flow that its block's width wraps is laid out
//! once at that width: its fit-content width is the width, known
//! without a layout at its unbroken width.

use crate::support;

use std::{cell::RefCell, rc::Rc};
use support::oracle::assert_matches_full;
use support::{document, element, text};
use vapors_dom::Dom;
use vapors_elements::Viewport;

const CSS: &str = ".column { width: 200px; }";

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

#[test]
fn a_wrapped_paragraph_whose_text_changes_is_laid_out_at_its_width_only() {
    // Given: a paragraph on several lines
    let mut doc = document();
    doc.add_stylesheet("column.css", CSS).expect("parses");
    let body = doc.body();
    let column = element(&mut doc, body, "div", "column");
    let words = text(
        &mut doc,
        column,
        "one two three four five six seven eight nine ten",
    );
    doc.update(VIEW).expect("updates");

    // When: other words, still on several lines
    doc.set_text(
        words,
        "ten nine eight seven six five four three two one zero",
    );
    doc.update(VIEW).expect("updates");

    // Then
    assert_eq!(doc.text_layouts_built(), WRAPPED_PARAGRAPH_LAYOUTS);
    assert_matches_full(&Rc::new(RefCell::new(doc)), VIEW, "after the words change");
}
