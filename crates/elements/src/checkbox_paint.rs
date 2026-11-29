//! A checkbox's mark (3-E3b): when checked, Chromium's tick in
//! `--vapors-mark-color` over the border box, drawn in its largest
//! centred square as Chromium draws it (action 55). The box itself
//! (border, background, radius) is the element's own, from the
//! user-agent sheet or the app's.

use std::rc::Rc;

use vapors_scene::{IconId, Item};
use vapors_shapes::IconPath;
use vapors_text::{Icon, IconStroke};

use crate::layout::{BoxRect, Content, LayoutBox};
use crate::paint::PaintInput;
use crate::painting::Painting;

/// Chromium 157's tick, read from its rendering of checked boxes of 13
/// to 100 px (gui-bench `results/action-55/oracle/`): a stroke through
/// (0.2, 0.5), (0.4, 0.7) and (0.8, 0.2) of the box, 0.16 of its side
/// wide, with butt ends and a miter join (the icon stroker's).
const TICK_PATH: &str = "M2 5L4 7L8 2";
const TICK_WIDTH: f32 = 1.6;

thread_local! {
    static TICK: Rc<Icon> = Rc::new(tick());
}

fn tick() -> Icon {
    let path = IconPath::parse(TICK_PATH).expect("the tick's path parses");
    let strokes = vec![IconStroke {
        path,
        width: TICK_WIDTH,
    }];
    Icon::new([0.0, 0.0, 10.0, 10.0], strokes).expect("the tick is a valid icon")
}

/// Paints the mark of `layout_box` when it is a checked checkbox, over
/// its border box `border_box`.
pub(crate) fn paint(
    layout_box: &LayoutBox,
    border_box: BoxRect,
    input: &PaintInput<'_>,
    out: &mut Painting,
) {
    let (Some(true), &Content::Element(node)) = (layout_box.checked, &layout_box.content) else {
        return;
    };
    if layout_box.switch {
        return; // a switch draws a track and a knob (`switch.rs`)
    }
    let used = &input.used[&node];
    if !used.visible || !used.native() {
        return; // `appearance: none` draws no mark (`style/appearance.rs`)
    }
    if border_box.width <= 0.0 || border_box.height <= 0.0 || used.parts.mark_color.a <= 0.0 {
        return;
    }
    let icon = IconId(out.slabs.icons.insert(TICK.with(Rc::clone)));
    let rect = input.snapped(border_box);
    let colour = used.parts.mark_color;
    out.scene.push(Item::Icon { icon, rect, colour });
}
