//! A checkbox's mark (3-E3b): when checked, Chromium's tick in
//! `--vapors-mark-color` over the border box, drawn in its largest
//! centred square as Chromium draws it (action 55). The box itself
//! (border, background, radius) is the element's own, from the
//! user-agent sheet or the app's.
//!
//! Two routes draw the tick, cut at [`RASTER_MAX_DEVICE_PX`] of the
//! square's side (Q32, 2026-11-29):
//! - up to it, an atlas icon (`Item::Icon`, zeno coverage), as an svg
//!   icon is: it draws the same pixels at 1 and 4 samples, which every
//!   demo is held to (`gpu_demos.rs`, flat-scene F7 Q7);
//! - above it, a run-time shape (`Item::Shape`, `checkbox_tick_shape.rs`),
//!   which draws at any size: a mask the size of a large box did not fit
//!   the atlas's largest page and failed the frame.
//!
//! The cut can be retired, leaving the shape route alone, once shapes
//! draw the same pixels at 1 and 4 samples (or the demos' check admits
//! shapes): moving icons onto shapes is one-scene's open question
//! (`svg_route.rs`).

use std::rc::Rc;

use vapors_scene::{Color, IconId, Item, Rect};
use vapors_shapes::IconPath;
use vapors_text::{Icon, IconStroke};

use crate::layout::{BoxRect, Content, LayoutBox};
use crate::paint::PaintInput;
use crate::painting::Painting;

/// Chromium 157's tick, read from its rendering of checked boxes of 13
/// to 100 px (gui-bench `results/action-55/oracle/`): a stroke through
/// (0.2, 0.5), (0.4, 0.7) and (0.8, 0.2) of the box, 0.16 of its side
/// wide, with butt ends and a miter join (the stroker's, on both routes).
pub(crate) const TICK_PATH: &str = "M2 5L4 7L8 2";
pub(crate) const TICK_WIDTH: f32 = 1.6;
pub(crate) const VIEW_BOX: [f32; 4] = [0.0, 0.0, 10.0, 10.0];

/// The largest side, in device px, of the square a tick is drawn as an
/// atlas icon; above it, as a shape. An svg icon's limit
/// (`svg_limit::MAX_DEVICE_PX`), for the same atlas.
pub(crate) const RASTER_MAX_DEVICE_PX: f32 = 256.0;

thread_local! {
    static TICK: Rc<Icon> = Rc::new(tick());
}

fn tick() -> Icon {
    let path = IconPath::parse(TICK_PATH).expect("the tick's path parses");
    let strokes = vec![IconStroke {
        path,
        width: TICK_WIDTH,
    }];
    Icon::new(VIEW_BOX, strokes).expect("the tick is a valid icon")
}

/// Paints the mark of `layout_box` when it is a checked checkbox, over
/// its border box `border_box`. A checkbox that draws no shape releases
/// the one it drew before; one whose tick the shape cache refuses (past
/// its largest) is not drawn, and the update refuses it after paint.
pub(crate) fn paint(
    layout_box: &LayoutBox,
    border_box: BoxRect,
    input: &PaintInput<'_>,
    out: &mut Painting,
) {
    let (Some(checked), &Content::Element(node)) = (layout_box.checked(), &layout_box.content)
    else {
        return;
    };
    let colour = ticked((layout_box, node), checked, border_box, input);
    let side = border_box.width.min(border_box.height) * input.scale;
    match colour {
        Some(colour) if side > RASTER_MAX_DEVICE_PX => {
            let drawn = crate::checkbox_tick_shape::paint(node, border_box, colour, input, out);
            if let Err(reason) = drawn {
                input.shapes.borrow_mut().release(node);
                input.refused_ticks.borrow_mut().push((node, side, reason));
            }
        }
        Some(colour) => {
            input.shapes.borrow_mut().release(node);
            push_icon(input.snapped(border_box), colour, out);
        }
        None => input.shapes.borrow_mut().release(node),
    }
}

/// The tick's colour when `layout_box`, `node`'s, draws one.
fn ticked(
    (layout_box, node): (&LayoutBox, vapors_dom::NodeId),
    checked: bool,
    border_box: BoxRect,
    input: &PaintInput<'_>,
) -> Option<Color> {
    // a switch draws a track and a knob (`switch.rs`)
    if !checked || layout_box.switch() || border_box.width <= 0.0 || border_box.height <= 0.0 {
        return None;
    }
    let used = &input.used[&node];
    // `appearance: none` draws no mark (`style/appearance.rs`)
    let colour = used.parts.mark_color;
    (used.visible && used.native() && colour.a > 0.0).then_some(colour)
}

/// The tick as an atlas icon over `snapped`, the border box in whole
/// device px, cut to its centred square (`square_band`).
fn push_icon(snapped: Rect, colour: Color, out: &mut Painting) {
    let icon = IconId(out.slabs.icons.insert(TICK.with(Rc::clone)));
    let rect = square_band(snapped);
    out.scene.push(Item::Icon { icon, rect, colour });
}

/// The whole device pixels holding `snapped`'s centred square: along its
/// longer side, from the floor of the square's start to the ceiling of
/// its end. The icon is drawn centred in its rect (`xMidYMid meet`), so
/// the tick lands where it does in the whole box, and the mask is at
/// most one pixel longer than the square, however far the box is
/// stretched.
fn square_band(snapped: Rect) -> Rect {
    let (width, height) = (snapped.width(), snapped.height());
    let side = width.min(height);
    let band = |start: f32, length: f32| {
        let spare = length - side;
        (
            start + (spare / 2.0).floor(),
            start + (spare / 2.0 + side).ceil(),
        )
    };
    let (left, right) = band(snapped.left, width);
    let (top, bottom) = band(snapped.top, height);
    Rect::new(left, top, right, bottom)
}
