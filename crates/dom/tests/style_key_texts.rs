//! The texts a `StyleKey` gives an element at creation: `class_attribute`
//! reads as `class_names` over the joined literal names, the form it had
//! when it built the text twice, and `each_attribute` hands out what
//! `attributes` lists, in its order.

use vapors_dom::{SCOPE_ATTRIBUTE, StyleKey, class_names};

const fn key(
    scope: Option<&'static str>,
    classes: &'static [&'static str],
    toggles: &'static [&'static str],
    style: Option<&'static str>,
    attributes: &'static [(&'static str, &'static str)],
) -> StyleKey {
    StyleKey {
        site: "src/texts.wisp:1:1",
        scope,
        tag: "div",
        classes,
        toggles,
        attributes,
        style,
        bound: &[],
        winners: vapors_dom::Winners::Unanalysed,
    }
}

/// Keys with no class, one, several; no directive, one, several; with
/// and without a scope, a style and other attributes.
static KEYS: [StyleKey; 7] = [
    key(None, &[], &[], None, &[]),
    key(Some("a.wisp"), &["row"], &[], None, &[]),
    key(Some("a.wisp"), &["cell", "c-number"], &[], None, &[]),
    key(None, &[], &["on"], None, &[]),
    key(None, &[], &["on", "wide", "dim"], Some("height: 4px"), &[]),
    key(
        Some("b.wisp"),
        &["row"],
        &["marked", "wide"],
        Some("height: 24px"),
        &[("role", "row")],
    ),
    key(
        Some("b.wisp"),
        &["a", "b", "c"],
        &["x", "y"],
        None,
        &[("type", "checkbox"), ("name", "n")],
    ),
];

/// The class text as it was built before: the literal names joined,
/// then `class_names` over the directives that are on.
fn reference(key: &StyleKey, mask: u64) -> String {
    let on: Vec<(&str, bool)> = (key.toggles.iter().enumerate())
        .map(|(index, name)| (*name, mask & (1 << index) != 0))
        .collect();
    class_names(&key.classes.join(" "), &on)
}

#[test]
fn the_class_text_reads_as_class_names_over_the_joined_literal_names_for_every_mask() {
    for (at, key) in KEYS.iter().enumerate() {
        for mask in 0..(1u64 << key.toggles.len()) {
            // When
            let text = key.class_attribute(mask);

            // Then
            assert_eq!(text, reference(key, mask), "key {at}, mask {mask:#b}");
        }
    }
}

#[test]
fn a_key_with_two_classes_and_one_directive_on_separates_each_name_with_one_space() {
    // Given
    let key = &KEYS[6];

    // When, Then
    assert_eq!(key.class_attribute(0), "a b c");
    assert_eq!(key.class_attribute(0b10), "a b c y");
    assert_eq!(KEYS[3].class_attribute(0b1), "on");
    assert_eq!(KEYS[4].class_attribute(0b101), "on dim");
}

#[test]
fn each_attribute_hands_out_the_scope_class_style_then_the_other_attributes() {
    // Given
    let key = &KEYS[5];
    let mut taken = Vec::new();

    // When
    key.each_attribute(|name, value| taken.push((name, value)));

    // Then
    let expected = [
        (SCOPE_ATTRIBUTE, "b.wisp"),
        ("class", "row"),
        ("style", "height: 24px"),
        ("role", "row"),
    ];
    let taken: Vec<(&str, &str)> = taken
        .iter()
        .map(|(name, value)| (*name, value.as_str()))
        .collect();
    assert_eq!(taken, expected);
}

#[test]
fn attributes_lists_what_each_attribute_hands_out_for_every_key() {
    for (at, key) in KEYS.iter().enumerate() {
        // Given
        let mut taken = Vec::new();

        // When
        key.each_attribute(|name, value| taken.push((name, value)));

        // Then
        assert_eq!(key.attributes(), taken, "key {at}");
    }
}

#[test]
fn a_key_with_no_class_and_no_directive_has_no_class_attribute() {
    // Given
    let key = &KEYS[0];

    // When
    let names: Vec<&str> = key.attributes().iter().map(|(name, _)| *name).collect();

    // Then
    assert!(!names.contains(&"class"), "{names:?}");
}
