//! A checked checkbox's tick (action 55): Chromium's, in
//! `--vapors-mark-color`, in the border box's centred square; an atlas
//! icon while that square is at most 256 device px, a run-time shape
//! above (`checkbox_paint.rs`, Q32), freed when the box stops drawing it.

use crate::support;

use support::{document, element};
use vapors_dom::Dom;
use vapors_elements::{Document, Viewport};
use vapors_scene::{Color, Item, Rect};
use vapors_shapes::IconPath;
use vapors_text::{Icon, IconStroke};

/// What one update paints for the tick.
#[derive(Debug, PartialEq)]
enum Mark {
    /// An atlas icon: the icon, its rect and its colour.
    Icon(Icon, Rect, Color),
    /// A shape: its transform from the tick's 0..10 units to device px.
    Shape([f32; 6], Color),
}

/// Chromium 157's tick (`checkbox_paint.rs`); the paint fixture
/// `checkbox_paint` holds both routes' pixels to Chromium's.
fn chromium_tick() -> Icon {
    let path = IconPath::parse("M2 5L4 7L8 2").expect("parses");
    let strokes = vec![IconStroke { path, width: 1.6 }];
    Icon::new([0.0, 0.0, 10.0, 10.0], strokes).expect("valid")
}

fn at(scale: f32) -> Viewport {
    Viewport {
        width: 400.0,
        height: 1000.0,
        scale,
    }
}

/// The marks one update of `doc` at `scale` paints.
fn marks(doc: &mut Document, scale: f32) -> Vec<Mark> {
    let painted = doc.update(at(scale)).expect("updates");
    let scene = painted.scene().to_scene();
    (scene.items().iter())
        .filter_map(|item| match item {
            Item::Icon { icon, rect, colour } => {
                Some(Mark::Icon((**painted.icon(*icon)).clone(), *rect, *colour))
            }
            Item::Shape(shape) => Some(Mark::Shape(shape.transform, shape.colour)),
            _ => None,
        })
        .collect()
}

/// A checkbox in a flex row `height` tall, styled `style`, its mark
/// green.
fn row(height: &str, checked: bool, style: &str) -> (Document, vapors_dom::NodeId) {
    let mut doc = document();
    let body = doc.body();
    let input = element(&mut doc, body, "input", "");
    doc.set_attribute(input, "type", "checkbox");
    if checked {
        doc.set_attribute(input, "checked", "");
    }
    let css = format!(
        "body {{ margin: 0; display: flex; height: {height}; --vapors-mark-color: #00ff00; }} {style}"
    );
    doc.add_stylesheet("app.css", &css).expect("parses");
    (doc, input)
}

fn green() -> Color {
    Color::from_rgba8(0, 255, 0, 255)
}

#[test]
fn a_checked_box_draws_chromiums_tick_over_its_border_box_and_an_unchecked_none() {
    // Given: a 20 px box
    let style = "input { margin: 0; width: 20px; height: 20px; }";
    let (mut on, _) = row("20px", true, style);
    let (mut off, _) = row("20px", false, style);

    // When
    let (checked, unchecked) = (marks(&mut on, 1.0), marks(&mut off, 1.0));

    // Then: over the whole border box, as Chromium places it, not the
    // content box inside the 1 px border
    let whole = Rect::new(0.0, 0.0, 20.0, 20.0);
    assert_eq!(checked, [Mark::Icon(chromium_tick(), whole, green())]);
    assert_eq!(unchecked, []);
}

#[test]
fn a_stretched_box_draws_its_tick_over_the_pixels_of_its_centred_square() {
    // Given: an unsized box stretched to 13 x 34 (x 4..17, y 3..37) by
    // a 40 px row; its centred square is y 13.5..26.5
    let (mut doc, _) = row("40px", true, "");

    // When
    let found = marks(&mut doc, 1.0);

    // Then: the icon over y 13..27, in which it is centred at 13.5
    let band = Rect::new(4.0, 13.0, 17.0, 27.0);
    assert_eq!(found, [Mark::Icon(chromium_tick(), band, green())]);
}

#[test]
fn a_very_tall_stretched_box_keeps_a_square_sized_icon() {
    // Given: an unsized box stretched to 13 x 3994 by a 4000 px row
    let (mut doc, _) = row("4000px", true, "");

    // When
    let found = marks(&mut doc, 1.0);

    // Then: the icon over y 1993..2007, not the box's 3994 px
    let band = Rect::new(4.0, 1993.0, 17.0, 2007.0);
    assert_eq!(found, [Mark::Icon(chromium_tick(), band, green())]);
}

#[test]
fn a_square_of_256_device_px_is_an_icon_and_one_past_it_a_shape() {
    // Given: at 2x, 128 CSS px is 256 device px and 129 is 258
    let size = |px: u32| format!("input {{ margin: 0; width: {px}px; height: {px}px; }}");
    let (mut at_cut, _) = row("200px", true, &size(128));
    let (mut past, _) = row("200px", true, &size(129));

    // When
    let (at_cut, past) = (marks(&mut at_cut, 2.0), marks(&mut past, 2.0));

    // Then: 25.8 device px per unit of the tick's 10
    let whole = Rect::new(0.0, 0.0, 256.0, 256.0);
    assert_eq!(at_cut, [Mark::Icon(chromium_tick(), whole, green())]);
    assert_eq!(
        past,
        [Mark::Shape([25.8, 0.0, 0.0, 25.8, 0.0, 0.0], green())]
    );
}

#[test]
fn a_very_large_box_draws_its_tick_as_a_shape_in_its_centred_square() {
    // Given: 3000 x 2000 CSS px at 2x
    let style = "input { margin: 0; width: 3000px; height: 2000px; flex-shrink: 0; }";
    let (mut doc, _) = row("2000px", true, style);

    // When
    let found = marks(&mut doc, 2.0);

    // Then: 400 device px per unit, the 4000 px square 1000 px in
    assert_eq!(
        found,
        [Mark::Shape([400.0, 0.0, 0.0, 400.0, 1000.0, 0.0], green())]
    );
}
