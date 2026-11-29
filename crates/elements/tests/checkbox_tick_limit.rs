//! A checkbox's tick past the largest the shape route draws (the shape
//! cache's 4096 device px per unit of its 10, a square of about 40960
//! device px, `checkbox_tick_shape.rs`) refuses the update,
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
fn page(side: impl std::fmt::Display) -> (Document, NodeId) {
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

#[test]
fn a_tick_whose_rounding_crosses_the_shape_caches_most_is_refused_not_a_panic() {
    // Given: 18204.4453125 CSS px at 2.25x, a square of 40960 device px
    // in f32, but 4096.0005 device px per unit in the cache's arithmetic
    // (the branch review): one answer, the cache's, decides
    let (mut doc, _) = page(18_204.445_312_5);
    let at = Viewport {
        scale: 2.25,
        ..AT_2X
    };

    // When
    let errors = doc.update(at).err().expect("refused");

    // Then
    let text: Vec<String> = errors.iter().map(ToString::to_string).collect();
    assert_eq!(text.len(), 1, "{text:?}");
    assert!(
        text[0].contains("4096.0005 device pixels per unit"),
        "{text:?}"
    );
}

#[test]
fn a_tick_a_scale_change_makes_too_large_is_refused() {
    // Given: 20481 CSS px, drawn at 1x (20481 device px)
    let (mut doc, _) = page(20_481);
    let at_1x = Viewport {
        scale: 1.0,
        ..AT_2X
    };
    doc.update(at_1x).expect("drawn at 1x");

    // When
    let errors = doc.update(AT_2X).err().expect("refused at 2x");

    // Then
    let text: Vec<String> = errors.iter().map(ToString::to_string).collect();
    assert!(
        text.len() == 1
            && text[0].contains("<input class=\"giant\">")
            && text[0].contains("40962 device px"),
        "{text:?}"
    );
}

#[test]
fn a_box_grown_past_the_most_at_the_same_scale_is_refused_once() {
    // Given: a small box drawn at 2x, its paint kept for the next update
    let (mut doc, input) = page(20_481);
    doc.set_attribute(input, "class", "giant small");
    doc.update(AT_2X).expect("drawn small");

    // When: it grows past the most, the update painting from the kept
    // paint (where a debug build also paints every box fresh)
    doc.set_attribute(input, "class", "giant");
    let errors = doc.update(AT_2X).err().expect("refused");

    // Then: one refusal, not one from each paint
    assert_eq!(errors.len(), 1, "{errors:?}");
}
