//! `Attributes` against a `BTreeMap` given the same writes: what each
//! name reads as, and the order of iteration.

use std::collections::BTreeMap;

use crate::attributes::Attributes;

/// Sequences of (name, text) writes: names out of order, a name written
/// twice, a name that is a prefix of another, an empty text.
const WRITES: [&[(&str, &str)]; 5] = [
    &[],
    &[("class", "row")],
    &[
        ("style", "a"),
        ("class", "b"),
        ("id", "c"),
        ("data-wisp", "d"),
    ],
    &[
        ("class", "one"),
        ("id", "x"),
        ("class", "two"),
        ("class", ""),
    ],
    &[
        ("data", "1"),
        ("data-x", "2"),
        ("d", "3"),
        ("data-", "4"),
        ("d", "5"),
    ],
];

fn both(writes: &[(&str, &str)]) -> (Attributes, BTreeMap<String, String>) {
    let mut attributes = Attributes::default();
    let mut reference = BTreeMap::new();
    for (name, text) in writes {
        attributes.set(name, (*text).to_owned());
        reference.insert((*name).to_owned(), (*text).to_owned());
    }
    (attributes, reference)
}

#[test]
fn iteration_is_in_name_order_with_each_name_s_last_text() {
    for writes in WRITES {
        // Given
        let (attributes, reference) = both(writes);

        // When
        let listed: Vec<(&str, &str)> = attributes.iter().collect();

        // Then
        let expected: Vec<(&str, &str)> = (reference.iter())
            .map(|(name, text)| (name.as_str(), text.as_str()))
            .collect();
        assert_eq!(listed, expected, "{writes:?}");
        let keys: Vec<&str> = attributes.keys().collect();
        let expected: Vec<&str> = reference.keys().map(String::as_str).collect();
        assert_eq!(keys, expected, "{writes:?}");
    }
}

#[test]
fn a_name_reads_as_its_last_text_and_a_name_never_written_as_none() {
    for writes in WRITES {
        // Given
        let (attributes, reference) = both(writes);

        // When, Then
        for name in [
            "class",
            "id",
            "style",
            "d",
            "data",
            "data-",
            "data-x",
            "data-wisp",
            "absent",
            "",
        ] {
            let expected = reference.get(name).map(String::as_str);
            assert_eq!(attributes.get(name), expected, "{name} after {writes:?}");
            assert_eq!(
                attributes.contains_key(name),
                expected.is_some(),
                "{name} after {writes:?}"
            );
        }
    }
}

#[test]
fn indexing_a_held_name_gives_its_text() {
    // Given
    let (attributes, _) = both(WRITES[2]);

    // When, Then
    assert_eq!(&attributes["id"], "c");
}

#[test]
fn attributes_collected_from_pairs_read_as_written_one_by_one() {
    // Given
    let pairs = [("b", "2"), ("a", "1"), ("b", "3")];

    // When
    let collected: Attributes = (pairs.iter())
        .map(|(name, text)| ((*name).to_owned(), (*text).to_owned()))
        .collect();

    // Then
    let (written, _) = both(&pairs);
    let listed: Vec<(&str, &str)> = collected.iter().collect();
    assert_eq!(listed, written.iter().collect::<Vec<_>>());
}

#[test]
fn a_key_s_shared_texts_and_texts_written_at_run_time_read_alike() {
    for writes in WRITES {
        // Given: the same writes, every text shared in one and owned in the other
        let (owned, _) = both(writes);
        let mut borrowed = Attributes::default();
        for (name, text) in writes {
            borrowed.set_shared(name, std::rc::Rc::from(*text));
        }

        // When, Then
        let listed: Vec<(&str, &str)> = borrowed.iter().collect();
        assert_eq!(listed, owned.iter().collect::<Vec<_>>(), "{writes:?}");
    }
}

#[test]
fn a_name_written_at_run_time_is_kept_after_its_source_is_gone() {
    // Given
    let mut attributes = Attributes::default();
    let name = String::from("data-") + "made";

    // When
    attributes.set(&name, "1".to_owned());
    drop(name);
    attributes.set_shared("class", std::rc::Rc::from("row"));
    attributes.set("data-made", "2".to_owned());

    // Then
    let listed: Vec<(&str, &str)> = attributes.iter().collect();
    assert_eq!(listed, [("class", "row"), ("data-made", "2")]);
}

#[test]
fn writing_a_shared_attribute_gives_this_element_its_own_text_and_leaves_the_copy() {
    // Given: a key's attributes and a copy of them, as a second element of the key takes
    let mut first = Attributes::default();
    first.set_shared("class", std::rc::Rc::from("row"));
    first.set_shared("style", std::rc::Rc::from("height: 4px"));
    let second = first.clone();
    assert!(first.shares(&second, "class") && first.shares(&second, "style"));

    // When
    first.set("class", "row marked".to_owned());

    // Then
    assert_eq!(first.get("class"), Some("row marked"));
    assert_eq!(second.get("class"), Some("row"));
    assert!(
        !first.shares(&second, "class"),
        "a written text is the element's own"
    );
    assert!(
        first.shares(&second, "style"),
        "an unwritten text stays shared"
    );
}

/// A key's attributes as two elements of the key hold them (the texts
/// shared), and the same written as an element's own.
fn shared_and_own() -> (Attributes, Attributes, Attributes) {
    let mut shared = Attributes::default();
    let mut own = Attributes::default();
    for (name, text) in [
        ("class", "row tall"),
        ("data-wisp", "a.wisp"),
        ("style", "height: 4px"),
    ] {
        shared.set_shared(name, std::rc::Rc::from(text));
        own.set(name, text.to_owned());
    }
    let second = shared.clone();
    (shared, second, own)
}

#[test]
fn a_copy_without_a_name_matches_what_it_was_made_from_and_reads_no_shared_text() {
    // Given: two elements of one key, and the kept copy of the first without its style
    let (first, second, own) = shared_and_own();
    let kept = first.without("style");
    assert_eq!(
        kept.iter().collect::<Vec<_>>(),
        [("class", "row tall"), ("data-wisp", "a.wisp")]
    );
    let before = crate::attributes::texts_compared();

    // When, Then: the other element of the key matches, with no text read
    assert!(kept.matches_without(&second, "style"));
    assert!(kept.matches_without(&first, "style"));
    assert_eq!(
        crate::attributes::texts_compared(),
        before,
        "a shared text was compared by its characters"
    );

    // and an element holding equal texts of its own matches too, by reading them
    assert!(kept.matches_without(&own, "style"));
    assert_eq!(crate::attributes::texts_compared(), before + 2);
}

#[test]
fn a_copy_does_not_match_attributes_that_differ_in_a_text_a_name_or_their_number() {
    // Given
    let (first, second, _) = shared_and_own();
    let kept = first.without("style");
    let with = |change: fn(&mut Attributes)| {
        let mut other = second.clone();
        change(&mut other);
        other
    };

    // When, Then
    assert!(
        !kept.matches_without(&with(|a| a.set("class", "row".to_owned())), "style"),
        "a text"
    );
    assert!(
        !kept.matches_without(&with(|a| a.set("id", "x".to_owned())), "style"),
        "one more"
    );
    assert!(
        !kept.matches_without(&with(|a| a.set("zz", "x".to_owned())), "style"),
        "one more, last"
    );
    assert!(
        !kept.matches_without(&first.without("class"), "style"),
        "one fewer"
    );
    // a name that sorts where `class` does, with the same texts in the same places
    let renamed: Attributes = [("clasz", "row tall"), ("data-wisp", "a.wisp")]
        .iter()
        .map(|(name, text)| ((*name).to_owned(), (*text).to_owned()))
        .collect();
    assert!(!kept.matches_without(&renamed, "style"), "a name");
    // the name left out is left out of the other side too, whatever its text
    assert!(kept.matches_without(&with(|a| a.set("style", "width: 9px".to_owned())), "style"));
    // and is not ignored when another name is the one left out
    assert!(!kept.matches_without(&second, "class"));
}
