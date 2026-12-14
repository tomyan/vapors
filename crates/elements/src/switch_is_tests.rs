//! Which elements are switches (`switch.rs` `is_switch`): an `input`
//! with the `switch` attribute whose type is `checkbox`, and no other.

use crate::node::Element;
use crate::switch::is_switch;

/// A tag, its attributes, and whether the element is a switch.
type Case = (&'static str, &'static [(&'static str, &'static str)], bool);

fn element(tag: &str, attributes: &[(&str, &str)]) -> Element {
    let mut element = Element::new(tag);
    for (name, text) in attributes {
        element.attributes.set(name, (*text).to_owned());
    }
    element
}

#[test]
fn only_an_input_of_type_checkbox_with_the_switch_attribute_is_a_switch() {
    let cases: [Case; 8] = [
        ("input", &[("type", "checkbox"), ("switch", "")], true),
        ("input", &[("type", "CHECKBOX"), ("switch", "")], true),
        ("input", &[("type", "checkbox")], false),
        ("input", &[("switch", "")], false),
        ("input", &[("type", "text"), ("switch", "")], false),
        ("div", &[("type", "checkbox"), ("switch", "")], false),
        ("button", &[("switch", "")], false),
        ("div", &[], false),
    ];
    for (tag, attributes, expected) in cases {
        // Given
        let element = element(tag, attributes);

        // When
        let switch = is_switch(&element);

        // Then
        assert_eq!(switch, expected, "<{tag}> with {attributes:?}");
    }
}
