//! The element boxes built with no child's box under them: deferred
//! rows and regions' roots.

use vapors_dom::NodeId;

use super::{LayoutBox, Source};

/// Whether `node`'s box `built` stands with no child's box under it: a
/// deferred row (never one built `shallow`, its children's boxes kept)
/// or, with `regions`, a region's root.
pub(super) fn built_alone(
    source: &Source<'_>,
    node: NodeId,
    built: &mut LayoutBox,
    (shallow, regions): (bool, bool),
) -> bool {
    if super::row_defer::defers(source, node, shallow) {
        // no member is seen by the width-free walk, so the row keeps no
        // width-free answer
        built.width_free = false;
        return true;
    }
    let root = regions.then(|| super::region::build::region_root(source, node));
    let Some(Some(row)) = root else {
        return false;
    };
    built.region = true;
    // The width-free walk (`tree_width_free.rs`) sees no member of a
    // region, whose root is a leaf. A row in the form holds nothing
    // that reads the root's parent's width (no growth, percentage,
    // wrap or baseline alignment: `region_row_form.rs`), so its
    // root's own style decides. No other form is proven so: its
    // root keeps no width-free answer.
    built.width_free &= row;
    true
}
