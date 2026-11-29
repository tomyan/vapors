//! A checkbox's tick drawn as a run-time shape (`document_shapes.rs`),
//! as an svg on the shapes route is: for a tick whose square is past
//! `checkbox_paint::RASTER_MAX_DEVICE_PX`, which as an atlas mask could
//! outgrow the atlas's largest page and fail the frame.

use vapors_dom::NodeId;
use vapors_scene::Color;
use vapors_shapes::{IconPath, Paint};

use crate::checkbox_paint::{TICK_PATH, TICK_WIDTH, VIEW_BOX};
use crate::layout::BoxRect;
use crate::paint::PaintInput;
use crate::painting::Painting;
use crate::svg_shapes::{PaintedShape, item};

/// What names the tick in the shape cache's messages.
const SITE: &str = "a checked checkbox's tick (checkbox_tick_shape.rs)";

thread_local! {
    static PATH: IconPath = IconPath::parse(TICK_PATH).expect("the tick's path parses");
}

/// Pushes `node`'s tick in `colour` over `border_box`, in its centred
/// square (the svg route's `xMidYMid meet` transform), acquired for it.
///
/// # Panics
/// When the shape cache refuses the tick: only past its 4096 device px
/// per unit, a box over 40960 device px.
pub(crate) fn paint(
    node: NodeId,
    border_box: BoxRect,
    colour: Color,
    input: &PaintInput<'_>,
    out: &mut Painting,
) {
    let transform = crate::svg_shapes_paint::transform(VIEW_BOX, border_box, input);
    let tick = acquired(node, transform[0], colour, input);
    input.shapes.borrow_mut().ticks.insert(node);
    out.scene.push(item(input.shapes, &tick, transform));
}

/// The tick acquired for `node` at `px_per_unit` device pixels per unit.
fn acquired(node: NodeId, px_per_unit: f32, colour: Color, input: &PaintInput<'_>) -> PaintedShape {
    let paint = Paint::Stroke { width: TICK_WIDTH };
    let refs = PATH.with(|path| {
        let spec = [(SITE, path, paint, px_per_unit)];
        input.shapes.borrow_mut().use_for(node, &spec)
    });
    let at = refs.unwrap_or_else(|reason| panic!("{reason}"))[0];
    PaintedShape {
        part: 0,
        at,
        stroke: Some(TICK_WIDTH),
        colour,
    }
}
