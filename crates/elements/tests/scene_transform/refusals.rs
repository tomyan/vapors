//! What a scene transform refuses (docs/plans/one-tree.md, D1): a node
//! that is no scene node, a second watch, and a sink's error, which is
//! kept once however often the sink fails.

use crate::support;

use support::scene_hits_page::page;
use support::scene_transforms::at;

fn refused_with(refusals: &[String], needle: &str) {
    assert!(
        refusals.iter().any(|refusal| refusal.contains(needle)),
        "{needle:?} not in {refusals:?}"
    );
}

#[test]
fn a_transform_set_on_a_div_is_refused_naming_it_and_the_fix() {
    // Given
    let page = page("");

    // When
    page.set(page.side, at(1.0));

    // Then
    let refusals = page.refusals();
    refused_with(&refusals, "set_scene_transform on <div class=\"side\">");
    refused_with(&refusals, "`group`, `mesh`, `camera` or `light`");
    assert_eq!(page.doc.borrow().scene_transform(page.side), None);
}

#[test]
fn a_transform_set_on_the_scene_anchor_is_refused() {
    // Given: the scene's root node has no transform to set
    let page = page("");

    // When
    page.set(page.scene, at(1.0));

    // Then
    refused_with(&page.refusals(), "set_scene_transform on <scene>");
}

#[test]
fn a_watch_on_a_div_is_refused_and_its_sink_never_called() {
    // Given
    let page = page("");

    // When
    let seen = page.watch_transform(page.side);
    page.set(page.side, at(1.0));

    // Then
    refused_with(
        &page.refusals(),
        "watch_scene_transform on <div class=\"side\">",
    );
    assert!(seen.borrow().is_empty());
}

#[test]
fn a_second_watch_on_an_anchor_is_refused_and_the_first_kept() {
    // Given
    let page = page("");
    let first = page.watch_transform(page.a);

    // When
    let second = page.watch_transform(page.a);
    page.set(page.a, at(1.0));

    // Then
    refused_with(&page.refusals(), "it is already watched");
    assert_eq!((first.borrow().len(), second.borrow().len()), (1, 0));
}

#[test]
fn a_failing_sink_refuses_the_next_update_once_however_often_it_fails() {
    // Given
    let page = page("");
    let calls = page.watch_failing(page.a, "<Mesh>: the surface is gone");

    // When: three sets, each another value
    for x in [1.0, 2.0, 3.0] {
        page.set(page.a, at(x));
    }

    // Then: called each time; one refusal, naming the component
    let refusals = page.refusals();
    let named: Vec<_> = (refusals.iter())
        .filter(|refusal| refusal.contains("<Mesh>: the surface is gone"))
        .collect();
    assert_eq!(*calls.borrow(), 3);
    assert_eq!(named.len(), 1, "{refusals:?}");
    assert!(named[0].contains("<mesh class=\"a\">"), "{named:?}");
}

#[test]
fn a_failing_sink_leaves_the_held_transform_and_counts_no_write() {
    // Given
    let page = page("");
    let _calls = page.watch_failing(page.a, "<Mesh>: the surface is gone");

    // When
    page.set(page.a, at(1.0));

    // Then: the store was not written, so the document holds nothing
    assert_eq!(page.doc.borrow().scene_transform(page.a), None);
    assert_eq!(page.writes(), 0);
}

#[test]
fn a_failing_sink_is_tried_again_by_an_equal_set() {
    // Given
    let page = page("");
    let calls = page.watch_failing(page.a, "<Mesh>: the surface is gone");
    page.set(page.a, at(1.0));

    // When
    page.set(page.a, at(1.0));

    // Then
    assert_eq!(*calls.borrow(), 2);
}
