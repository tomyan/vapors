//! A box's own painting: an element's shadows, background and border
//! and its place among the hits, or a text run (`paint.rs`).

use vapors_dom::NodeId;
use vapors_scene::{Color, Item, Quad, Rect, Shadow, TextId};

use crate::corners;
use crate::layout::{BoxRect, Content, InlineRun, LayoutBox};
use crate::paint::PaintInput;
use crate::painting::Painting;
use crate::style::BoxShadow;

/// One box's own painting: an element's shadows, background and
/// border, or a run's text; its children are painted in their turn.
pub(crate) fn paint_own(
    boxes: &[LayoutBox],
    rects: &[BoxRect],
    index: usize,
    input: &mut PaintInput<'_>,
    out: &mut Painting,
) {
    match &boxes[index].content {
        // one call of `paint_element`: with a second, in a region's own
        // arm, it and the painters it calls were no longer inlined, 300
        // instructions a painted box (E674, Callgrind)
        Content::Element(node) => {
            paint_element(*node, rects[index], input, out);
            if boxes[index].region {
                crate::layout::region::paint::members(*node, rects[index], input, out);
            }
        }
        Content::Text(run) => paint_text(run, rects[index], input, out),
        Content::Vacant => unreachable!("a vacant slot is no box's child"),
    }
}

/// The element's place among the elements the pointer can hit, then its
/// decoration (`paint_decoration`).
fn paint_element(node: NodeId, rect: BoxRect, input: &PaintInput<'_>, out: &mut Painting) {
    let used = &input.used[&node];
    if used.visible && used.takes_pointer {
        let clip = input.clip.map(|clip| clip.rect);
        out.hits.push((node, crate::clip::within(clip, rect)));
        out.cursors.insert(node, used.cursor);
        let radii = crate::clip_rounded::border_radii(rect, used.decoration.radii);
        out.own_radii = radii.iter().any(|r| *r > 0.0).then_some((node, radii));
    }
    paint_decoration(node, rect, input, out);
}

/// The element's shadows, then its background and border, unless it is
/// hidden; a background that became the canvas's is not painted again.
#[expect(
    clippy::inline_always,
    reason = "one painter shared by paint_box and region paint; out of line it cost about 70 instructions a painted box (E674, E675, Callgrind)"
)]
#[inline(always)]
pub(crate) fn paint_decoration(
    node: NodeId,
    rect: BoxRect,
    input: &PaintInput<'_>,
    out: &mut Painting,
) {
    paint_decoration_used((node, &input.used[&node]), rect, input, out);
}

/// [`paint_decoration`] with the style `used`: a node-free instance's
/// template element, which `node`, its root, stands for (E712).
pub(crate) fn paint_decoration_used(
    (node, used): (NodeId, &crate::style::Used),
    rect: BoxRect,
    input: &PaintInput<'_>,
    out: &mut Painting,
) {
    if !used.visible {
        return;
    }
    out.visible.insert(node);
    let border_box = input.snapped(rect);
    let decoration = &used.decoration;
    let radii = corners::fitted(decoration.radii.map(|r| r * input.scale), border_box);
    for shadow in decoration.shadows.iter().rev() {
        let item = shadow_item(shadow, border_box, radii, input.scale);
        out.scene.push(Item::Shadow(item));
    }
    let background = if input.propagated == Some(node) {
        Color::default()
    } else {
        used.background
    };
    let border = decoration.border.map(|w| w * input.scale);
    if background.a > 0.0 || border.iter().any(|w| *w > 0.0) {
        let quad = Quad {
            rect: border_box,
            background,
            border,
            border_colors: decoration.border_colors,
            radii,
        };
        out.scene.push(Item::Quad(quad));
    }
    #[cfg(feature = "test-support")]
    crate::test_items::paint(node, input, out);
}

/// A CSS outer shadow as the scene draws it: the border box moved by
/// the offset and grown by the spread, corners grown with it.
fn shadow_item(shadow: &BoxShadow, caster: Rect, radii: [f32; 4], scale: f32) -> Shadow {
    let [dx, dy] = shadow.offset.map(|v| v * scale);
    let spread = shadow.spread * scale;
    Shadow {
        rect: Rect::new(
            caster.left + dx - spread,
            caster.top + dy - spread,
            caster.right + dx + spread,
            caster.bottom + dy + spread,
        ),
        radii: radii.map(|r| corners::spread(r, spread)),
        blur: shadow.blur * scale,
        color: shadow.color,
        caster,
        caster_radii: radii,
    }
}

#[expect(
    clippy::inline_always,
    reason = "one painter shared by paint_box and region paint; out of line it cost about 70 instructions a painted box (E674, E675, Callgrind)"
)]
#[inline(always)]
pub(crate) fn paint_text(
    run: &InlineRun,
    rect: BoxRect,
    input: &mut PaintInput<'_>,
    out: &mut Painting,
) {
    let layout = input
        .cache
        .layout(input.fonts, input.scale, run, Some(rect.width));
    crate::paint_inline::paint_spans(run, &layout, rect, input, out);
    let origin = [rect.x * input.scale, rect.y * input.scale];
    let ink = layout.ink().offset(origin);
    let text = TextId(out.slabs.texts.insert(layout));
    out.scene.push(Item::Text { text, origin, ink });
}
