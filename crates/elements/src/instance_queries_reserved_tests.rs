//! Each property and hint entry point called on a compact row's
//! member answers as the ordinary mount does, or makes the row ordinary
//! first, with no panic.

use vapors_dom::{Dom, PropertyValue};

use super::super::selected_page::{scene, viewport};
use super::pair::{FIX, Side, sides};

/// Calls `write` on the ordinary side's cell, which must lay out after
/// it, then on the compact side's, which must be made ordinary once
/// and then read back and paint as the ordinary side.
fn assert_written_alike(write: impl Fn(&mut Side)) {
    // Given: the ordinary side written, and laid out
    let (mut compact, mut ordinary) = sides();
    write(&mut ordinary);
    ordinary
        .doc
        .update(viewport())
        .expect("the ordinary side lays out after the write");

    // When
    write(&mut compact);

    // Then
    assert_made_ordinary_once(&compact);
    let read = |side: &Side| side.doc.current_property(side.cell, "value").cloned();
    assert_eq!(
        read(&compact),
        read(&ordinary),
        "the property read back\n{FIX}"
    );
    compact
        .doc
        .update(viewport())
        .expect("the compact side lays out after the write");
    assert_eq!(
        scene(&compact.doc),
        scene(&ordinary.doc),
        "the paint after the write\n{FIX}"
    );
}

/// Calls `hint` on the ordinary side's cell, which must lay out after
/// it, then on the compact side's, which must be made ordinary once
/// first (the hint marks the node itself) and then paint alike.
fn assert_hinted_alike(hint: impl Fn(&mut Side)) {
    // Given: the ordinary side hinted, and laid out
    let (mut compact, mut ordinary) = sides();
    hint(&mut ordinary);
    ordinary
        .doc
        .update(viewport())
        .expect("the ordinary side lays out after the hint");

    // When
    hint(&mut compact);

    // Then
    assert_made_ordinary_once(&compact);
    compact
        .doc
        .update(viewport())
        .expect("the compact side lays out after the hint");
    assert_eq!(
        scene(&compact.doc),
        scene(&ordinary.doc),
        "the paint after the hint\n{FIX}"
    );
}

/// The compact side's row is a node now, made so by one mutation.
fn assert_made_ordinary_once(compact: &Side) {
    assert!(
        !compact.doc.is_node_free(compact.root),
        "the row is still compact\n{FIX}"
    );
    let made_ordinary = compact.doc.compact_counts().materialised_by_mutation;
    assert_eq!(made_ordinary, 1, "the row was made ordinary once\n{FIX}");
}

#[test]
fn value_on_a_compact_member_answers_as_the_ordinary_mount_does() {
    // Given
    let (compact, ordinary) = sides();

    // When
    let answers = [&ordinary, &compact].map(|side| side.doc.value(side.cell));

    // Then
    assert_eq!(answers[0], answers[1], "{FIX}");
}

#[test]
fn current_property_on_a_compact_member_answers_as_the_ordinary_mount_does() {
    // Given
    let (compact, ordinary) = sides();

    // When
    let answers =
        [&ordinary, &compact].map(|side| side.doc.current_property(side.cell, "value").cloned());

    // Then
    assert_eq!(answers[0], answers[1], "{FIX}");
}

#[test]
fn set_property_on_a_compact_member_materialises_as_the_ordinary_mount_does() {
    assert_written_alike(|side| {
        side.doc
            .set_property(side.cell, "value", PropertyValue::Text("7".to_owned()));
    });
}

#[test]
fn set_property_if_changed_on_a_compact_member_materialises_as_the_ordinary_mount_does() {
    assert_written_alike(|side| {
        side.doc
            .set_property_if_changed(side.cell, "value", PropertyValue::Text("7".to_owned()));
    });
}

#[test]
fn hint_hover_fill_on_a_compact_member_materialises_as_the_ordinary_mount_does() {
    assert_hinted_alike(|side| side.doc.hint_hover_fill(side.cell));
}
