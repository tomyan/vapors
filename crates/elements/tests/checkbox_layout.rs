//! A checkbox's box and mark (3-E3b): Chromium's 13 x 13 px with its
//! margins, stretched across a flex line as Chromium's is; when
//! checked, Chromium's tick in `--vapors-mark-color` (action 55).

use crate::support;

use support::{document, element, viewport};
use vapors_dom::Dom;
use vapors_elements::Document;
use vapors_scene::{Color, Item, Rect};
use vapors_shapes::IconPath;
use vapors_text::{Icon, IconStroke};

/// Chromium 157's tick, read from its rendering of checked boxes of 13
/// to 100 px (action 55): a stroke through (0.2, 0.5), (0.4, 0.7) and
/// (0.8, 0.2) of the box, 0.16 of it wide, butt ends and a miter join.
fn chromium_tick() -> Icon {
    let path = IconPath::parse("M2 5L4 7L8 2").expect("parses");
    Icon::new(
        [0.0, 0.0, 10.0, 10.0],
        vec![IconStroke { path, width: 1.6 }],
    )
    .expect("valid")
}

/// Each icon one update paints: the icon, its rect and its colour.
fn icons(doc: &mut Document) -> Vec<(Icon, Rect, Color)> {
    let painted = doc.update(viewport(100.0, 100.0)).expect("updates");
    let scene = painted.scene().to_scene();
    (scene.items().iter())
        .filter_map(|item| match *item {
            Item::Icon { icon, rect, colour } => {
                Some(((**painted.icon(icon)).clone(), rect, colour))
            }
            _ => None,
        })
        .collect()
}

/// A document with one checkbox in a flex row of `height`.
fn row(height: &str, checked: bool, style: &str) -> (Document, vapors_dom::NodeId) {
    let mut doc = document();
    let body = doc.body();
    let input = element(&mut doc, body, "input", "");
    doc.set_attribute(input, "type", "checkbox");
    if checked {
        doc.set_attribute(input, "checked", "");
    }
    doc.add_stylesheet(
        "app.css",
        &format!("body {{ margin: 0; display: flex; height: {height}; }} {style}"),
    )
    .expect("parses");
    (doc, input)
}

#[test]
fn a_checkbox_without_a_size_is_chromiums_13_by_13_with_its_margins() {
    // Given: a row as tall as the checkbox, so nothing stretches
    let (mut doc, input) = row("19px", false, "");

    // When
    let painted = doc.update(viewport(100.0, 100.0)).expect("updates");

    // Then: the natural size and the UA border make 13; margins 3 3 3 4
    let r = painted.border_box(input).expect("a box");
    assert_eq!((r.x, r.y, r.width, r.height), (4.0, 3.0, 13.0, 13.0));
}

#[test]
fn a_checkbox_stretches_across_a_flex_line_as_chromiums_does() {
    // Given: a 40 px row (`fixtures/checkbox.boxes.json`)
    let (mut doc, input) = row("40px", false, "");

    // When
    let painted = doc.update(viewport(100.0, 100.0)).expect("updates");

    // Then
    let r = painted.border_box(input).expect("a box");
    assert_eq!((r.width, r.height), (13.0, 34.0));
}

#[test]
fn a_checked_box_draws_chromiums_tick_over_its_border_box_and_an_unchecked_none() {
    // Given: a 20 px box, the mark colour from a token
    let green = Color::from_rgba8(0, 255, 0, 255);
    let style =
        "input { margin: 0; width: 20px; height: 20px; } body { --vapors-mark-color: #00ff00; }";
    let (mut on, _) = row("20px", true, style);
    let (mut off, _) = row("20px", false, style);

    // When
    let (checked, unchecked) = (icons(&mut on), icons(&mut off));

    // Then: the tick over the whole border box, as Chromium places it,
    // not over the content box inside the 1 px border
    assert_eq!(
        checked,
        [(chromium_tick(), Rect::new(0.0, 0.0, 20.0, 20.0), green)]
    );
    assert_eq!(unchecked, []);
}

#[test]
fn a_stretched_box_draws_its_tick_in_the_largest_centred_square_as_chromiums() {
    // Given: an unsized box stretched to 13 x 34 by a 40 px row
    let (mut doc, _) = row("40px", true, "");

    // When
    let found = icons(&mut doc);

    // Then: over the border box (x 4..17, y 3..37), drawn in its centred
    // 13 px square (y 10.5..23.5): no ink above or below it
    assert_eq!(found.len(), 1, "{found:?}");
    let (icon, rect, _) = &found[0];
    assert_eq!(*rect, Rect::new(4.0, 3.0, 17.0, 37.0));
    let coverage = icon.rasterize([13, 34]);
    let row_ink = |y: usize| coverage.data[y * 13..(y + 1) * 13].iter().any(|&c| c > 0);
    let inked: Vec<usize> = (0..34).filter(|&y| row_ink(y)).collect();
    assert!(
        inked.iter().all(|&y| (10..24).contains(&y)) && !inked.is_empty(),
        "rows with ink: {inked:?}"
    );
}
