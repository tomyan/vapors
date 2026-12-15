//! A share key read in place from an element (`ShareKeyRef`) hashes as
//! the owned key made from it and is that key and no other.

// A closure that only calls a method of the key is not redundant here:
// the method's path is not general over the lifetime `viewed` gives the
// key (the compiler refuses `ShareKeyRef::owned` in its place).
#![allow(clippy::redundant_closure_for_method_calls)]

use std::collections::BTreeSet;

use vapors_css::tree::States;
use vapors_dom::{BoundProperty, SCOPE_ATTRIBUTE};

use super::{Keyed, ShareKey, ShareKeyRef, keys_owned};
use crate::attributes::Attributes;

/// What an element holds that its share key reads.
#[derive(Clone)]
struct Parts {
    key: usize,
    parent: usize,
    states: States,
    toggles: u64,
    bound: Vec<(BoundProperty, String)>,
    attributes: Vec<(&'static str, &'static str)>,
}

fn base() -> Parts {
    Parts {
        key: 0x1000,
        parent: 0x2000,
        states: States::default(),
        toggles: 0b101,
        bound: vec![
            (BoundProperty::Height, "height: 4px".into()),
            (
                BoundProperty::BackgroundColor,
                "background-color: red".into(),
            ),
        ],
        attributes: vec![("data-kind", "a"), ("role", "row")],
    }
}

fn selected() -> BTreeSet<String> {
    ["data-kind", "role", "class", SCOPE_ATTRIBUTE]
        .map(str::to_owned)
        .into()
}

fn attributes(parts: &Parts) -> Attributes {
    let mut held = Attributes::default();
    for (name, value) in &parts.attributes {
        held.set(name, (*value).to_owned());
    }
    held
}

/// `read` given the key read in place from `parts`.
fn viewed<T>(parts: &Parts, read: impl FnOnce(&ShareKeyRef<'_>) -> T) -> T {
    let (held, selected) = (attributes(parts), selected());
    read(&ShareKeyRef {
        key: parts.key,
        parent: parts.parent,
        states: parts.states,
        toggles: parts.toggles,
        bound: &parts.bound,
        attributes: &held,
        selected: &selected,
    })
}

/// The owned key of `parts`.
fn owned_of(parts: &Parts) -> ShareKey {
    viewed(parts, |key| key.owned())
}

/// Each way an element can differ from `base` in what its key reads.
fn differing() -> Vec<(&'static str, Parts)> {
    let change = |name, edit: fn(&mut Parts)| {
        let mut parts = base();
        edit(&mut parts);
        (name, parts)
    };
    vec![
        change("the key", |p| p.key += 8),
        change("the parent", |p| p.parent += 8),
        change("the states", |p| p.states = States::HOVER),
        change("the toggles", |p| p.toggles ^= 1),
        change("a bound text", |p| {
            p.bound[1].1 = "background-color: blue".into();
        }),
        change("one bound text fewer", |p| _ = p.bound.pop()),
        change("the bound texts in the other order", |p| p.bound.swap(0, 1)),
        change("an attribute's value", |p| p.attributes[0].1 = "b"),
        change("an attribute's name", |p| p.attributes[0].0 = "data-sort"),
        change("one attribute fewer", |p| _ = p.attributes.pop()),
        change("a bound text moved into an attribute's value", |p| {
            p.attributes[1].1 = "height: 4px";
            p.bound.remove(0);
        }),
    ]
}

#[test]
fn a_key_read_in_place_hashes_and_compares_as_the_owned_key_made_from_it() {
    let mut every = differing();
    every.push(("nothing", base()));
    for (name, parts) in &every {
        // When: the element's key read in place, and owned
        let (hash, owned) = viewed(parts, |key| (key.hash(), key.owned()));

        // Then: one hash, and the key read in place is the owned one
        assert_eq!(hash, owned.hash(), "{name}");
        assert!(viewed(parts, |key| key.is(&owned)), "{name}");
    }
}

#[test]
fn a_key_read_in_place_is_not_the_owned_key_of_an_element_that_differs() {
    let owned = owned_of(&base());
    for (name, parts) in differing() {
        // When, Then: against the base element's owned key, either way
        assert!(!viewed(&parts, |key| key.is(&owned)), "{name}");
        let theirs = owned_of(&parts);
        assert!(!viewed(&base(), |key| key.is(&theirs)), "{name}, reversed");
        assert_ne!(owned, theirs, "{name}: the owned keys");
    }
}

#[test]
fn an_attribute_no_sheet_selects_and_the_class_and_scope_are_not_in_the_key() {
    // Given: the base element with an unselected attribute, a class and
    // a scope attribute
    let mut parts = base();
    parts.attributes.extend([
        ("title", "ignored"),
        ("class", "row"),
        (SCOPE_ATTRIBUTE, "scope"),
    ]);

    // Then: its key is the base element's
    let owned = owned_of(&base());
    assert!(viewed(&parts, |key| key.is(&owned)));
    assert_eq!(viewed(&parts, |key| key.hash()), owned.hash());
    assert_eq!(owned_of(&parts), owned);
}

#[test]
fn a_table_finds_by_a_key_read_in_place_what_was_kept_by_the_owned_key() {
    // Given: a table holding the base element's key and one that
    // differs in a bound text
    let mut table = Keyed::default();
    let other = differing().remove(4).1;
    table.insert(owned_of(&base()), "base");
    table.insert(owned_of(&other), "other");

    // When, Then: each is found by its element, and a third is not
    let third = differing().remove(7).1;
    assert_eq!(viewed(&base(), |key| table.get(key).copied()), Some("base"));
    assert_eq!(viewed(&other, |key| table.get(key).copied()), Some("other"));
    assert_eq!(viewed(&third, |key| table.get(key).copied()), None);

    // and a key kept again replaces what it held
    let before = keys_owned();
    table.insert(owned_of(&base()), "again");
    assert_eq!(
        viewed(&base(), |key| table.get(key).copied()),
        Some("again")
    );
    assert_eq!(
        keys_owned() - before,
        1,
        "one owned key for the insert, none for the lookups"
    );
}

#[test]
fn two_keys_of_one_hash_each_find_and_replace_their_own_value() {
    // Given: a table holding another element's key under the base
    // element's hash, as when the two hash alike
    let (hash, other) = (owned_of(&base()).hash(), differing().remove(4).1);
    let mut table = Keyed::default();
    table
        .by_hash
        .insert(hash, vec![(owned_of(&other), "other")]);
    let found = |table: &Keyed<_>| viewed(&base(), |key| table.get(key).copied());

    // When, Then: the base element finds nothing under the other's key
    assert_eq!(found(&table), None);

    // and its own value, kept and kept again, beside the other's
    for value in ["base", "again"] {
        table.insert(owned_of(&base()), value);
        assert_eq!(found(&table), Some(value));
        let held: Vec<_> = table.by_hash[&hash].iter().map(|(_, v)| *v).collect();
        assert_eq!(held, ["other", value]);
    }
}
