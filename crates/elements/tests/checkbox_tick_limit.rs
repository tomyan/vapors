//! A checkbox's tick past the largest the shape route draws (40960
//! device px of square, `checkbox_tick_shape.rs`) refuses the update,
//! naming the checkbox, as the atlas refused it before (df948235); paint
//! does not panic, and the document updates again once it is smaller.

use crate::support;

use support::{document, element};
use vapors_dom::{Dom, NodeId};
use vapors_elements::{Document, Viewport};
use vapors_scene::Item;

const AT_2X: Viewport = Viewport {
    width: 200.0,
    height: 200.0,
    scale: 2.0,
};

/// A checked checkbox `side` CSS px square.
fn page(side: u32) -> (Document, NodeId) {
    let mut doc = document();
    let body = doc.body();
    let input = element(&mut doc, body, "input", "giant");
    doc.set_attribute(input, "type", "checkbox");
    doc.set_attribute(input, "checked", "");
    let css = format!(
        "body {{ margin: 0; }} input {{ display: block; margin: 0; width: {side}px; height: {side}px; }} \
         input.small {{ width: 20px; height: 20px; }}"
    );
    doc.add_stylesheet("app.css", &css).expect("parses");
    (doc, input)
}

#[test]
fn a_tick_past_the_largest_shape_refuses_the_update_naming_the_checkbox() {
    // Given: 20481 CSS px at 2x, a 40962 device px square
    let (mut doc, _) = page(20_481);

    // When
    let errors = doc.update(AT_2X).err().expect("refused");

    // Then
    let text: Vec<String> = errors.iter().map(ToString::to_string).collect();
    assert_eq!(text.len(), 1, "{text:?}");
    assert!(
        text[0].contains("<input class=\"giant\">") && text[0].contains("40962 device px"),
        "{text:?}"
    );
}

#[test]
fn a_document_refused_for_its_tick_updates_once_the_checkbox_is_smaller() {
    // Given
    let (mut doc, input) = page(20_481);
    assert!(doc.update(AT_2X).is_err());

    // When
    doc.set_attribute(input, "class", "giant small");

    // Then
    assert!(doc.update(AT_2X).is_ok());
}

#[test]
fn a_tick_at_the_largest_shape_is_drawn() {
    // Given: 20480 CSS px at 2x, a 40960 device px square
    let (mut doc, _) = page(20_480);

    // When
    let painted = doc.update(AT_2X).expect("drawn");

    // Then: 4096 device px per unit, the shape cache's most
    let scene = painted.scene().to_scene();
    let shapes: Vec<f32> = (scene.items().iter())
        .filter_map(|item| match item {
            Item::Shape(shape) => Some(shape.transform[0]),
            _ => None,
        })
        .collect();
    assert_eq!(shapes, [4096.0]);
}
