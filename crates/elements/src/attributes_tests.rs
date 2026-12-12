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
fn a_name_borrowed_from_the_program_and_one_written_at_run_time_read_alike() {
    for writes in WRITES {
        // Given: the same writes, every name borrowed in one and owned in the other
        let (owned, _) = both(writes);
        let mut borrowed = Attributes::default();
        for (name, text) in writes {
            borrowed.set_static(name, (*text).to_owned());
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
    attributes.set_static("class", "row".to_owned());
    attributes.set("data-made", "2".to_owned());

    // Then
    let listed: Vec<(&str, &str)> = attributes.iter().collect();
    assert_eq!(listed, [("class", "row"), ("data-made", "2")]);
}
