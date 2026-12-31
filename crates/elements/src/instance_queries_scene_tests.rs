//! Each scene entry point called on a compact row's member refuses
//! as the ordinary mount does, naming the element, with no panic. The
//! refusal names the element through `describe` (check.rs), a read of
//! its own after each entry's first, so the message is compared too.

use vapors_dom::Dom;
use vapors_scene3d_model::Transform;

use super::pair::{FIX, Side, refusals, sides};

/// Calls `call` on the ordinary side's cell, which must refuse at the
/// next update (it is a `div`), then on the compact side's, which must
/// refuse alike.
fn assert_refused_alike(call: impl Fn(&mut Side)) {
    // Given: the ordinary side called, and its refusal
    let (mut compact, mut ordinary) = sides();
    call(&mut ordinary);
    let wanted = refusals(&mut ordinary.doc);
    assert!(
        !wanted.is_empty(),
        "the ordinary mount refused nothing, so nothing is compared\n{FIX}"
    );
    assert!(
        wanted.contains(r#"<div class=\"cell\">"#),
        "the refusal does not name the cell: {wanted}\n{FIX}"
    );

    // When
    call(&mut compact);

    // Then
    assert_eq!(refusals(&mut compact.doc), wanted, "{FIX}");
}

#[test]
fn watch_appearance_on_a_compact_member_refuses_as_the_ordinary_mount_does() {
    assert_refused_alike(|side| side.doc.watch_appearance(side.cell, Box::new(|_| Ok(()))));
}

#[test]
fn watch_hits_on_a_compact_member_refuses_as_the_ordinary_mount_does() {
    assert_refused_alike(|side| {
        side.doc
            .watch_hits(side.cell, "view", Box::new(|_| Ok(None)));
    });
}

#[test]
fn hits_moved_on_a_compact_member_refuses_as_the_ordinary_mount_does() {
    assert_refused_alike(|side| side.doc.hits_moved(side.cell));
}

#[test]
fn set_scene_transform_on_a_compact_member_refuses_as_the_ordinary_mount_does() {
    assert_refused_alike(|side| side.doc.set_scene_transform(side.cell, Transform::IDENTITY));
}

#[test]
fn watch_scene_transform_on_a_compact_member_refuses_as_the_ordinary_mount_does() {
    assert_refused_alike(|side| {
        side.doc
            .watch_scene_transform(side.cell, Box::new(|_| Ok(())));
    });
}
