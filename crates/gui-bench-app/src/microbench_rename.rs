//! The renamed scenario's target and write (`microbench.rs`): the middle
//! order row's name text, found by a search of every row, and the long
//! name set on it. The scenario searches while it prepares, so its
//! counted update is the write and the layout after it; [`Search`] is the
//! search alone, which `vapors-microbench` counts as a diagnostic.
use crate::app::Mounted;
use crate::headless::{by_class, with_rows};
use vapors_dom::{Dom, NodeId};

/// The middle row's new customer name: longer than any the dashboard
/// generates, so its cell is wider and the name's text is laid out again.
pub(crate) const LONG_NAME: &str = "Alexandria Montgomery-Smythe";

/// The middle order row's name text: every element's class is read to
/// find the names.
pub(crate) fn middle_name_text(mounted: &Mounted) -> NodeId {
    let doc = mounted.document.borrow();
    let names = by_class(&doc, "order-name");
    let name = names[names.len() / 2];
    doc.children(name)
        .into_iter()
        .next()
        .expect("the name's text")
}

/// Sets the name text `text` to [`LONG_NAME`].
pub(crate) fn set_long_name(mounted: &Mounted, text: NodeId) {
    mounted.document.borrow_mut().set_text(text, LONG_NAME);
}

/// Sets the middle order row's customer name to [`LONG_NAME`], for the
/// tests' freshly laid out pages.
#[cfg(test)]
pub(crate) fn rename_middle_row(mounted: &Mounted) {
    set_long_name(mounted, middle_name_text(mounted));
}

/// A dashboard just before the search for the renamed scenario's row.
pub struct Search {
    mounted: Mounted,
}

impl Search {
    /// The dashboard of `orders` orders mounted and laid out, as the
    /// renamed scenario's is when it searches.
    #[must_use]
    pub fn prepare(orders: usize) -> Self {
        Self {
            mounted: with_rows(orders),
        }
    }

    /// Makes the search and nothing else: the name text the renamed
    /// scenario writes to. The dashboard is borrowed, so a caller that
    /// counts this call does not count the dashboard's drop.
    #[must_use]
    pub fn act(&self) -> NodeId {
        middle_name_text(&self.mounted)
    }
}
