//! A scene node's local transform is held by the document
//! (docs/plans/one-tree.md, D1): a set that changes it calls the
//! anchor's sink before it returns; an equal set calls nothing; a value
//! set before the watch is kept for it; a removed anchor's sink goes
//! with it. What it costs is in `bounds`, what it refuses in `refusals`.

mod bounds;
mod refusals;

use std::rc::Rc;

use crate::support;

use glam::{Quat, Vec3};
use support::scene_hits_page::page;
use support::scene_transforms::at;
use vapors_dom::Dom;
use vapors_scene3d_model::Transform;

#[test]
fn a_transform_set_on_each_kind_of_scene_node_reaches_its_sink_once() {
    for tag in ["group", "mesh", "camera", "light"] {
        // Given
        let page = page("");
        let anchor = page.add(page.scene, tag);
        let seen = page.watch_transform(anchor);

        // When
        page.set(anchor, at(2.0));

        // Then
        assert_eq!(*seen.borrow(), [at(2.0)], "{tag}");
        assert_eq!(page.writes(), 1, "{tag}");
    }
}

#[test]
fn the_document_holds_the_transform_last_set() {
    // Given
    let page = page("");
    let _seen = page.watch_transform(page.a);

    // When
    page.set(page.a, at(1.0));
    page.set(page.a, at(3.0));

    // Then
    let doc = page.doc.borrow();
    assert_eq!(doc.scene_transform(page.a), Some(at(3.0)));
    assert_eq!(doc.scene_transform(page.b), None);
}

#[test]
fn the_same_transform_set_again_calls_nothing_and_changes_nothing() {
    // Given
    let page = page("");
    let seen = page.watch_transform(page.a);
    page.set(page.a, at(2.0));
    page.settle();

    // When
    page.set(page.a, at(2.0));

    // Then
    assert_eq!(seen.borrow().len(), 1);
    assert_eq!(page.writes(), 0);
    assert!(!page.doc.borrow_mut().take_changed());
}

#[test]
fn a_rotation_and_its_negative_are_one_write_each() {
    // Given: q and -q turn alike and differ in bits
    let page = page("");
    let seen = page.watch_transform(page.a);
    let turned = |sign: f32| {
        let half_turn = Quat::from_xyzw(0.0, sign, 0.0, 0.0);
        Transform::new(Vec3::ZERO, half_turn, Vec3::ONE).expect("a unit rotation")
    };
    page.set(page.a, turned(1.0));

    // When
    page.set(page.a, turned(-1.0));

    // Then
    assert_eq!(seen.borrow().len(), 2);
}

#[test]
fn a_zero_and_a_negative_zero_are_one_write_each() {
    // Given: 0.0 == -0.0, and their bits differ
    let page = page("");
    let seen = page.watch_transform(page.a);
    page.set(page.a, at(0.0));

    // When
    page.set(page.a, at(-0.0));

    // Then: compared by bits, not by ==
    assert_eq!(seen.borrow().len(), 2);
}

#[test]
fn a_transform_set_before_the_watch_is_kept_and_given_to_the_watch_once() {
    // Given
    let page = page("");
    page.set(page.a, at(1.0));
    page.set(page.a, at(4.0));
    let before = page.writes();

    // When
    let seen = page.watch_transform(page.a);

    // Then
    assert_eq!(before, 0);
    assert_eq!(*seen.borrow(), [at(4.0)]);
    assert_eq!(page.writes(), 1);
}

#[test]
fn a_watch_with_no_transform_set_calls_nothing() {
    // Given
    let page = page("");

    // When
    let seen = page.watch_transform(page.a);

    // Then
    assert!(seen.borrow().is_empty());
}

#[test]
fn a_removed_anchors_sink_is_dropped_with_its_subtree() {
    // Given: a mesh under the group, watched
    let page = page("");
    let seen = page.watch_transform(page.a);
    page.set(page.a, at(1.0));

    // When: the group is removed
    page.doc.borrow_mut().remove(page.craft);

    // Then: the document holds the sink's clone no more
    assert_eq!(Rc::strong_count(&seen), 1);
}

#[test]
#[should_panic(expected = "set_scene_transform: node")]
fn a_transform_set_on_a_removed_anchor_is_refused_by_the_arena() {
    // Given
    let page = page("");
    let _seen = page.watch_transform(page.a);
    page.doc.borrow_mut().remove(page.a);

    // When
    page.set(page.a, at(1.0));
}
