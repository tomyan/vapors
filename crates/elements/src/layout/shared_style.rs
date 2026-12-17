//! Taffy styles shared between boxes: a box holds its style by `Rc`,
//! shared with its element's used style, so the boxes of elements
//! styled alike (a list's rows) hold one style between them. The boxes
//! with no element style (vacant slots, kept children's placeholders,
//! anonymous text runs) share one style per thread for each kind.

use std::rc::Rc;

use taffy::{Display, Style};

thread_local! {
    static DEFAULT: Rc<Style> = Rc::new(Style::default());
    static RUN: Rc<Style> = Rc::new(Style {
        display: Display::Block,
        ..Style::default()
    });
}

/// Taffy's default style, for a box with no element style.
pub(crate) fn default_style() -> Rc<Style> {
    DEFAULT.with(Rc::clone)
}

/// The style of an anonymous box holding an inline run: a block.
pub(crate) fn run_style() -> Rc<Style> {
    RUN.with(Rc::clone)
}

/// Whether `a` and `b` are the same style: the same `Rc` at once,
/// otherwise field by field. One `Rc` holding a NaN (a `flex_grow`, say)
/// is the same style here, where `==` alone says it differs from itself.
pub(crate) fn same(a: &Rc<Style>, b: &Rc<Style>) -> bool {
    Rc::ptr_eq(a, b) || a == b
}

#[cfg(test)]
#[path = "shared_style_tests.rs"]
mod tests;
