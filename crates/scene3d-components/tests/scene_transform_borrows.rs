//! Where a transform may be set from (docs/plans/one-tree.md, D1): the
//! sink runs inside the document's borrow, so a set from an event
//! handler must not find the document borrowed, and a set while the
//! scene is borrowed is refused by the next update, naming the
//! component, without a panic inside the document and without a write.

mod support;

use support::hits::{CORNER, VIEWPORT};
use support::{Rig, at};
use vapors_dom::{Dom, Event};
use vapors_elements::Document;

#[test]
fn a_transform_set_from_an_event_handler_reaches_the_store() {
    // Given: a click on the page sets the mesh's transform
    let rig = Rig::new();
    rig.updated();
    let left = rig.signals.left;
    let body = rig.doc.borrow().body();
    let moves = move |_: &mut Event| left.set(at(-1.0));
    rig.doc.borrow_mut().listen(body, "click", Box::new(moves));
    let mounted = rig.doc.borrow_mut().take_scene_transform_writes();

    // When
    Document::pointer_pressed(&rig.doc, CORNER);
    Document::pointer_released(&rig.doc, CORNER);

    // Then
    assert_eq!(rig.follows(), 3);
    let clicked = rig.doc.borrow_mut().take_scene_transform_writes();
    assert_eq!(
        (mounted, clicked),
        (3, 1),
        "one per mounted node, then the mesh"
    );
    let scene = rig.scene.borrow();
    let group = scene.children(scene.root()).unwrap()[1];
    let mesh = scene.children(group).unwrap()[0];
    assert_eq!(scene.transform(mesh).unwrap(), at(-1.0));
}

#[test]
fn a_transform_set_while_the_scene_is_borrowed_is_refused_and_not_written() {
    // Given: something reads the scene, as its renderer does
    let rig = Rig::new();
    rig.updated();
    let reading = rig.scene.borrow();

    // When
    rig.signals.left.set(at(-1.0));
    drop(reading);

    // Then: the next update fails naming the component; the store and
    // the document's count are as they were
    let refused = rig.doc.borrow_mut().update(VIEWPORT).err();
    let refused = refused.expect("the update is refused");
    let refused: Vec<_> = refused.iter().map(ToString::to_string).collect();
    assert!(
        refused
            .iter()
            .any(|refusal| refusal
                .contains("<Mesh>: its transform was set while the scene is borrowed")),
        "{refused:?}"
    );
    let scene = rig.scene.borrow();
    let group = scene.children(scene.root()).unwrap()[1];
    let mesh = scene.children(group).unwrap()[0];
    assert_eq!(scene.transform(mesh).unwrap(), at(0.0));
}
