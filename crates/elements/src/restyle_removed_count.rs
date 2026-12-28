//! How many sibling walks removals started and how many siblings those
//! walks marked, since last taken (`restyle_children.rs`, `restyle_removed_runs.rs`): the tests' and
//! the proof mode's measure of the marks a removed run costs. Counted only
//! in tests and with feature `e712-diag`; elsewhere `count_walk` does
//! nothing. A walk is one survivor's, in one direction, or one move
//! out's, in both.

#[cfg(any(test, feature = "e712-diag"))]
thread_local! {
    static WALKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static MARKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// One walk a removal started, which marked `marked` siblings.
#[cfg_attr(not(any(test, feature = "e712-diag")), allow(unused_variables))]
pub(crate) fn count_walk(marked: usize) {
    #[cfg(any(test, feature = "e712-diag"))]
    {
        WALKS.with(|walks| walks.set(walks.get() + 1));
        MARKED.with(|count| count.set(count.get() + marked));
    }
}

/// The walks and marks since the last call.
#[cfg(any(test, feature = "e712-diag"))]
pub(crate) fn taken() -> (usize, usize) {
    (
        WALKS.with(|walks| walks.replace(0)),
        MARKED.with(|count| count.replace(0)),
    )
}

impl crate::document::Document {
    /// The sibling walks removals started and the siblings they marked
    /// since the last call (`restyle_removed_count.rs`).
    #[cfg(feature = "e712-diag")]
    #[doc(hidden)]
    #[must_use]
    pub fn e712_removal_marks_taken() -> (usize, usize) {
        taken()
    }
}
