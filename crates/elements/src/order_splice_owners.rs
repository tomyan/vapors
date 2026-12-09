//! Which reshaped slots the order splice edits (`order_splice.rs`):
//! every one, when no kept box was restacked and every freed box held a
//! stacking the splice takes out.

use super::{Declined, Kept};
use crate::changed_slots::ChangedSlots;
use crate::layout::{LayoutBox, Reshaped};
use crate::paint_order::Stackings;

/// The reshaped slots; `Declined` when a kept box was restacked, a freed
/// box held a stacking the splice does not take out (`Patched`), a top
/// context was freed other than under one reshaped slot whose path is
/// clear, or no slot was reshaped.
pub(super) fn owners<'a>(
    (boxes, kept): (&[LayoutBox], &Kept<'_>),
    stackings: &Stackings,
    changed: &'a ChangedSlots,
) -> Result<&'a [Reshaped], Declined> {
    if changed.stackings.restacked {
        return Err(Declined::Restacked);
    }
    if changed.stackings.freed_stacked {
        return Err(Declined::FreedStacked);
    }
    let one = match changed.reshaped.as_slice() {
        [reshaped] => Some(reshaped),
        _ => None,
    };
    // a freed top context's steps are one run, taken out by place in
    // `removals`, unless a thumb above it was moved after them; checked
    // before the owner count, as every freed stacking was before
    let clear = |slot| crate::order_splice_path::clear(boxes, stackings, kept.up, slot);
    if changed.stackings.freed_tops && !one.is_some_and(|reshaped| clear(reshaped.slot)) {
        return Err(Declined::FreedStacked);
    }
    if changed.reshaped.is_empty() {
        return Err(Declined::NotOneOwner);
    }
    Ok(&changed.reshaped)
}
