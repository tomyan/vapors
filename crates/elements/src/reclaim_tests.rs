//! Holding what removals free (`reclaim.rs`): the ids later nodes get
//! are the same with and without holding; a held node is dropped by
//! `reclaim`, within its budget, and a held id's used style is forgotten
//! by it.

use std::rc::Rc;

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::test_rows::viewport;

/// An element under the body with `children` child elements, each
/// listening with a handler holding `value`, after an update.
fn page(hold: bool, children: usize, value: &Rc<()>) -> (Document, NodeId, Vec<NodeId>) {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.hold_freed(hold);
    doc.declare_events(&["click"]);
    let group = doc.create_element("div");
    let mut made = vec![group];
    for _ in 0..children {
        let child = doc.create_element("div");
        let captured = Rc::clone(value);
        doc.listen(
            child,
            "click",
            Box::new(move |_| drop(Rc::clone(&captured))),
        );
        doc.append(group, child);
        made.push(child);
    }
    let body = doc.body();
    doc.append(body, group);
    doc.update(viewport()).expect("updates");
    (doc, group, made)
}

/// Every id made: a page's, then four more after its group is removed.
fn ids_made(hold: bool) -> Vec<NodeId> {
    let value = Rc::new(());
    let (mut doc, group, mut made) = page(hold, 3, &value);
    doc.remove(group);
    made.extend((0..4).map(|_| doc.create_element("span")));
    made
}

#[test]
fn ids_and_generations_are_the_same_with_and_without_holding() {
    // When
    let (plain, holding) = (ids_made(false), ids_made(true));

    // Then: the removed slots are taken again, by the same new nodes
    assert_eq!(plain, holding);
    let slot = |id: &NodeId| id.0 & 0xffff_ffff;
    assert!(
        holding[4..]
            .iter()
            .any(|id| holding[..4].iter().any(|old| slot(old) == slot(id))),
        "a removed slot is reused at once: {holding:?}"
    );
}

#[test]
fn without_holding_remove_drops_the_freed_nodes() {
    // Given
    let value = Rc::new(());
    let (mut doc, group, _) = page(false, 2, &value);

    // When
    doc.remove(group);

    // Then
    assert_eq!(Rc::strong_count(&value), 1);
    assert!(!doc.reclaim(usize::MAX), "nothing is held");
}

#[test]
fn with_holding_reclaim_drops_the_freed_nodes_within_its_budget() {
    // Given
    let value = Rc::new(());
    let (mut doc, group, _) = page(true, 2, &value);
    doc.remove(group);
    assert_eq!(Rc::strong_count(&value), 3, "both listeners held");

    // When: the first freed is a child, after which the other
    let left = doc.reclaim(1);

    // Then
    assert!(left);
    assert_eq!(Rc::strong_count(&value), 2);
    assert!(!doc.reclaim(usize::MAX), "all dropped");
    assert_eq!(Rc::strong_count(&value), 1);
}

#[test]
fn turning_holding_off_drops_the_held_nodes() {
    // Given
    let value = Rc::new(());
    let (mut doc, group, _) = page(true, 2, &value);
    doc.remove(group);

    // When
    doc.hold_freed(false);

    // Then
    assert_eq!(Rc::strong_count(&value), 1);
}

#[test]
fn with_holding_a_freed_nodes_used_style_is_forgotten_by_reclaim() {
    // Given
    let value = Rc::new(());
    let (mut doc, group, _) = page(true, 1, &value);
    let used = |doc: &Document| {
        doc.kept
            .as_ref()
            .expect("updated")
            .used
            .contains_key(&group)
    };
    assert!(used(&doc), "styled");

    // When
    doc.remove(group);
    let held = used(&doc);
    let _ = doc.reclaim(usize::MAX);

    // Then
    assert!(held, "kept until reclaim");
    assert!(!used(&doc));
}

#[test]
fn held_count_is_what_reclaim_has_left_to_drop() {
    // Given: a group and its two children freed while holding, each a
    // held node and a held used-style id (the page was updated)
    let value = Rc::new(());
    let (mut doc, group, _) = page(true, 2, &value);
    doc.remove(group);

    // When
    let held = doc.held_count();
    let _ = doc.reclaim(1);

    // Then
    assert_eq!((held, doc.held_count()), (6, 4), "one of each dropped");
}
