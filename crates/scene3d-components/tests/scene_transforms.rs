//! A mounted node's transform is the document's (docs/plans/one-tree.md,
//! D1): the store holds a copy with the same bits after every step, a
//! moved node is one write and one recomputed subtree, and a frame that
//! only moves a node gives the document no update to run.

mod support;

use support::follows::assert_store_follows;
use support::lights::LightsRig;
use support::many::ManyRig;
use support::{Rig, at};
use vapors_scene3d::Ambient;

#[test]
fn the_store_follows_the_document_through_every_step_of_the_page() {
    // Given: camera, group and mesh mounted
    let rig = Rig::new();
    let mounted = rig.follows();

    // When / Then: a mesh moves
    rig.signals.left.set(at(-1.0));
    assert_eq!(rig.follows(), 3);

    // the camera moves
    rig.signals.back.set(at(7.0));
    assert_eq!(rig.follows(), 3);

    // an {if} mounts another mesh, and drops it
    rig.signals.shown.set(true);
    assert_eq!(rig.follows(), 4);
    rig.signals.shown.set(false);
    assert_eq!((mounted, rig.follows()), (3, 3));
}

#[test]
fn the_store_follows_the_document_for_lights() {
    // Given: a sun and two lamps
    let rig = LightsRig::new(2, Ambient::NONE);

    // When
    rig.place.set(at(2.0));

    // Then
    let doc = rig.stage.doc.borrow();
    let scene = rig.scene.borrow();
    let sun = scene.lights()[0].0;
    assert_eq!(assert_store_follows(&doc, &scene), 3);
    assert_eq!(scene.transform(sun).unwrap(), at(2.0));
}

#[test]
#[should_panic(expected = "the store does not follow the document: <mesh>")]
fn a_transform_written_to_the_store_directly_is_caught() {
    // Given
    let rig = Rig::new();
    let node = {
        let scene = rig.scene.borrow();
        let group = scene.children(scene.root()).unwrap()[1];
        scene.children(group).unwrap()[0]
    };

    // When: the mesh is moved behind the document's back
    let moved = rig.scene.borrow_mut().set_transform(node, at(9.0));
    moved.unwrap();

    // Then
    rig.follows();
}

#[test]
fn one_of_100_meshes_moved_is_one_write_one_world_and_no_update() {
    // Given: B1; the pointer is nowhere
    let rig = ManyRig::new(100);

    // When
    rig.one.set(at(2.0));

    // Then
    assert_eq!(rig.cost(), (1, false, 1));
}

#[test]
fn a_group_of_4_meshes_moved_is_one_write_and_5_worlds() {
    // Given: B5
    let rig = ManyRig::new(4);

    // When
    rig.whole.set(at(2.0));

    // Then: the group's sink alone; the store recomputes its subtree
    assert_eq!(rig.cost(), (1, false, 5));
    let (doc, scene) = (rig.stage.doc.borrow(), rig.stage.scene.borrow());
    assert_eq!(assert_store_follows(&doc, &scene), 5);
}

#[test]
fn a_mesh_under_a_moved_group_keeps_its_own_transform() {
    // Given
    let rig = ManyRig::new(2);
    rig.one.set(at(1.0));
    rig.cost();

    // When
    rig.whole.set(at(2.0));

    // Then: the mesh's local is its own, and its world is the group's
    // times it
    let scene = rig.stage.scene.borrow();
    let group = scene.children(scene.root()).unwrap()[0];
    let mesh = scene.children(group).unwrap()[0];
    assert_eq!(scene.transform(mesh).unwrap(), at(1.0));
    drop(scene);
    rig.stage.scene.borrow_mut().update();
    let world = rig.stage.scene.borrow().world(mesh).unwrap();
    assert!((world.w_axis.x - 3.0).abs() < 1e-6, "{world:?}");
}
