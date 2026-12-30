//! The accessibility mirror attached mid-life with selection on (T11):
//! attaching makes every compact row ordinary, rows mounted while it is
//! attached mount ordinary, and once it detaches new rows mount compact,
//! each scene the one selection off paints.

use crate::document::Document;

use super::selected_page::{FIX, ROWS, mount_row, page, scene, viewport};

/// The page updated, then a mirror attached, a row mounted and an
/// update; then the mirror detached, a row mounted and an update. The
/// scenes after each, and the two rows' roots.
fn attached_then_detached(selected: bool, check: impl Fn(&Document, &str)) -> [String; 2] {
    let (mut doc, _) = page("", selected);
    doc.update(viewport()).expect("the first update");
    let taker = doc.ax_mirror_attach("mirror test").expect("attaches");
    let during = mount_row(&mut doc);
    doc.update(viewport()).expect("the update while attached");
    check(&doc, "attached");
    let attached = scene(&doc);
    assert!(
        !doc.compact_root_ids().contains(&during),
        "a row mounted while attached is ordinary\n{FIX}"
    );
    doc.ax_mirror_detach(taker).expect("detaches");
    let after = mount_row(&mut doc);
    doc.update(viewport()).expect("the update after detaching");
    check(&doc, "detached");
    if selected {
        assert_eq!(
            doc.compact_root_ids(),
            vec![after],
            "only the row mounted after detaching is compact\n{FIX}"
        );
    }
    [attached, scene(&doc)]
}

#[test]
fn a_mirror_attached_mid_life_makes_every_compact_row_ordinary_until_it_detaches() {
    // Given, When
    let ours = attached_then_detached(true, |doc, when| {
        let counts = doc.compact_counts();
        let wanted = match when {
            "attached" => (ROWS, 0),
            _ => (ROWS, 1),
        };
        assert_eq!(
            (counts.materialised_by_mutation, counts.live),
            wanted,
            "{when}: every row made ordinary by the attach, compact again only after\n{FIX}"
        );
    });
    let theirs = attached_then_detached(false, |_, _| {});

    // Then
    assert_eq!(ours, theirs, "scenes while attached and after\n{FIX}");
}

#[test]
fn a_row_mounted_while_a_mirror_is_attached_counts_as_refused_at_mount() {
    // Given: a selected page with a mirror attached
    let (mut doc, _) = page("", true);
    doc.update(viewport()).expect("the first update");
    let _taker = doc.ax_mirror_attach("mirror test").expect("attaches");

    // When: a row mounts
    mount_row(&mut doc);
    doc.update(viewport()).expect("the update while attached");

    // Then: refused at mount, so every instance is mounted or refused
    let counts = doc.compact_counts();
    assert_eq!(
        (counts.instances, counts.mounted, counts.refused_mount),
        (ROWS + 1, ROWS, 1),
        "the mount the mirror refused\n{FIX}"
    );
}
