use std::fmt;
use std::rc::Rc;

use super::{Hole, Sealed as _, ViaEffect as _};

/// An author type whose text could change: never sealed.
struct Price(u32);

impl fmt::Display for Price {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "£{}", self.0)
    }
}

/// What generated code asks, written as it writes it.
macro_rules! sealed {
    ($value:expr) => {{
        let hole = &Hole(&$value);
        hole.text_is_sealed()
    }};
}

#[test]
fn std_text_and_number_types_are_sealed() {
    // Given
    let (text, borrowed, count, ratio, on, letter) =
        (String::from("a"), "b", 3_u32, 0.5_f64, true, 'c');

    // When
    let answers = [
        sealed!(text),
        sealed!(borrowed),
        sealed!(count),
        sealed!(ratio),
        sealed!(on),
        sealed!(letter),
    ];

    // Then
    assert_eq!(answers, [true; 6]);
}

#[test]
fn an_unannotated_integer_and_float_resolve_to_sealed_defaults() {
    // Given
    let whole = 5;
    let part = 2.5;

    // When
    let answers = [sealed!(whole), sealed!(part)];

    // Then
    assert_eq!(answers, [true, true]);
    assert_eq!(
        (whole.to_string(), part.to_string()),
        ("5".into(), "2.5".into())
    );
}

#[test]
fn an_author_type_keeps_its_effect() {
    // Given
    let price = Price(4);

    // When
    let sealed = sealed!(price);

    // Then
    assert!(
        !sealed,
        "{price} must keep its effect: its Display is author code"
    );
}

#[test]
fn shared_and_referenced_text_keeps_its_effect() {
    // Given
    let shared: Rc<str> = Rc::from("x");
    let owned = String::from("y");
    let referenced = &owned;

    // When
    let answers = [sealed!(shared), sealed!(referenced)];

    // Then
    assert_eq!(answers, [false, false]);
}

#[test]
fn a_generic_value_keeps_its_effect_even_when_it_is_a_string() {
    // Given
    fn asked<T: fmt::Display>(value: &T) -> bool {
        sealed!(*value)
    }

    // When
    let sealed = asked(&String::from("z"));

    // Then
    assert!(
        !sealed,
        "rustc cannot see the sealed impl through a generic T"
    );
}
