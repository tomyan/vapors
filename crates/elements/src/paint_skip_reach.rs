//! How far past its border box a box may paint: what `paint_skip.rs`
//! asks before it leaves one unpainted.

use vapors_dom::NodeId;

use crate::layout::{Content, LayoutBox};
use crate::paint::PaintInput;
use crate::style::Used;

/// A run's glyphs reach at most this many font sizes past its box. An
/// assumption about the fonts, not read from them: a glyph that reaches
/// further is found by a debug build alone (`paint_skip_check.rs`).
/// Retired by a bound read from the run's font.
const GLYPH_REACH: f32 = 4.0;

/// Whether box `slot` paints at most `limit` CSS px past its border box,
/// and its part would hold scene items, hits and a cursor alone. Not so
/// for an inline element's rect, a range's track, a field's text origin,
/// a thumb or an image, which are read for elements that are not on
/// screen, nor for a lane's container, whose rows' ink is noted through
/// its part (`paint_lane_ink.rs`).
pub(crate) fn paints_within(
    slot: usize,
    layout_box: &LayoutBox,
    input: &PaintInput<'_>,
    limit: f32,
) -> bool {
    match &layout_box.content {
        Content::Vacant => false,
        Content::Text(run) => {
            let plain = run.spans.is_empty() && layout_box.run_of_field().is_none();
            plain && run.style.size * GLYPH_REACH <= limit
        }
        Content::Element(node) => {
            let holds_rows =
                input.stackings.scrolls(slot) || input.placement.framing.contains_key(&slot);
            let members_within =
                !layout_box.region || region_within(*node, layout_box, input, limit);
            !holds_rows
                && is_plain(layout_box)
                && reach(&input.used[node]) <= limit
                && members_within
        }
    }
}

/// Whether the members and runs of the region rooted at `node` paint
/// within `limit` of its border box. Its part paints them all: a
/// member's shadows and outline reach past the member's box as an
/// element's do, and a run's glyphs as a text box's; and either may be
/// placed past the root, which `paint_skip.rs` reads alone.
fn region_within(node: NodeId, layout_box: &LayoutBox, input: &PaintInput<'_>, limit: f32) -> bool {
    use crate::layout::region::paint::{reach_past_root, runs_plain_within};
    let size = layout_box.layout.size;
    let past = reach_past_root(node, [size.width, size.height], input, (reach, GLYPH_REACH));
    runs_plain_within(node, input, limit / GLYPH_REACH) && past <= limit
}

/// Whether an element's box is no image, icon, surface or control.
fn is_plain(layout_box: &LayoutBox) -> bool {
    let drawing = layout_box.image().is_some()
        || layout_box.icon().is_some()
        || layout_box.svg_shapes().is_some()
        || layout_box.surface().is_some();
    let control = layout_box.range().is_some()
        || layout_box.checked().is_some()
        || layout_box.switch()
        || layout_box.text_field();
    !drawing && !control
}

/// How far past its border box an element's shadows and outline paint,
/// CSS px, at most: a shadow's blur is counted twice, and inward spreads
/// and offsets as outward ones. Infinite when a length is not finite, so
/// the box is painted, which refuses it (`paint_refusals.rs`).
fn reach(used: &Used) -> f32 {
    let decoration = &used.decoration;
    let shadow = |shadow: &crate::style::BoxShadow| {
        let [dx, dy] = shadow.offset;
        dx.abs() + dy.abs() + shadow.spread.abs() + shadow.blur.abs() * 2.0
    };
    let ring = (decoration.outline).map_or(0.0, |ring| ring.offset.abs() + ring.width.abs());
    let reaches = decoration.shadows.iter().map(shadow).chain([ring]);
    reaches.fold(0.0, |most, reach| {
        // `f32::max` would drop a NaN
        if reach.is_finite() {
            most.max(reach)
        } else {
            f32::INFINITY
        }
    })
}

#[cfg(test)]
#[path = "paint_skip_reach_tests.rs"]
mod tests;
