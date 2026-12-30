//! `name_order` against `str::cmp`: the list is sorted by one and was
//! searched by the other, so they must agree on every pair.

use crate::attributes_order::name_order;

/// Names an element carries, and texts that are not names: empty, one a
/// prefix of another, equal lengths differing at the first, a middle and
/// the last byte, a NUL, and characters of two, three and four bytes.
const TEXTS: [&str; 28] = [
    "",
    "a",
    "b",
    "ab",
    "ba",
    "abc",
    "abd",
    "aXc",
    "class",
    "data",
    "data-",
    "data-x",
    "disabled",
    "id",
    "style",
    "tabindex",
    "tabindey",
    "Tabindex",
    "a\0",
    "a\0b",
    "\u{7f}",
    "é",
    "éa",
    "e\u{301}",
    "日本",
    "日本語",
    "🙂",
    "width: 12px; color: rgb(9 9 9)",
];

fn agrees(held: &str, name: &str) {
    assert_eq!(name_order(held, name), held.cmp(name), "{held:?} {name:?}");
}

#[test]
fn every_pair_of_the_texts_orders_as_str_cmp_orders_it() {
    for held in TEXTS {
        for name in TEXTS {
            agrees(held, name);
        }
    }
}

/// Every text of up to three of `letters`, the empty one first.
fn up_to_three(letters: &[char]) -> Vec<String> {
    let mut texts = vec![String::new()];
    let mut from = 0;
    for _ in 0..3 {
        let until = texts.len();
        for at in from..until {
            let longer = letters
                .iter()
                .map(|letter| format!("{}{letter}", texts[at]));
            texts.extend(longer.collect::<Vec<_>>());
        }
        from = until;
    }
    texts
}

#[test]
fn every_pair_of_short_texts_orders_as_str_cmp_orders_it() {
    // Given: 1 + 5 + 25 + 125 texts, of one- to four-byte characters
    let texts = up_to_three(&['a', 'b', '\u{7f}', 'é', '🙂']);
    assert_eq!(texts.len(), 156);

    // When, Then
    for held in &texts {
        for name in &texts {
            agrees(held, name);
        }
    }
}

#[test]
fn a_name_orders_before_the_longer_name_it_begins() {
    assert_eq!(name_order("data", "data-x"), std::cmp::Ordering::Less);
    assert_eq!(name_order("data-x", "data"), std::cmp::Ordering::Greater);
    assert_eq!(name_order("", "a"), std::cmp::Ordering::Less);
    assert_eq!(name_order("", ""), std::cmp::Ordering::Equal);
}

#[test]
fn a_shorter_name_with_a_later_byte_orders_after_a_longer_one() {
    // The order is by bytes first: a length-first order would put "id"
    // before "class" and change the order attributes serialise in.
    assert_eq!(name_order("id", "class"), std::cmp::Ordering::Greater);
    assert_eq!(name_order("é", "zz"), std::cmp::Ordering::Greater);
}
