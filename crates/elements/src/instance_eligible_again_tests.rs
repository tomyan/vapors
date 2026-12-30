//! A row made ordinary by a root class stays ordinary when the class goes
//! (T8): rows mounted after mount compact, its peers stay compact, its
//! scene is the one selection off paints, and removing it frees its ids.

use vapors_dom::{Dom, NodeId};

use crate::document::Document;

use super::selected_page::{FIX, ROWS, mount_row, page, reserved_ids, scene, viewport};

const CLIPS: &str = ".row.off { overflow: hidden; }";

/// The page with its first row's root given the `off` class for one
/// update, then the class taken away and a row mounted, then updated.
fn class_given_and_taken(selected: bool) -> (Document, Vec<NodeId>, NodeId) {
    let (mut doc, roots) = page(CLIPS, selected);
    doc.update(viewport()).expect("the first update");
    doc.toggle_classes(roots[0], &[("off", true)]);
    doc.update(viewport()).expect("the class's update");
    doc.toggle_classes(roots[0], &[("off", false)]);
    let added = mount_row(&mut doc);
    doc.update(viewport())
        .expect("the update after the class goes");
    (doc, roots, added)
}

#[test]
fn a_row_made_ordinary_stays_ordinary_when_its_refusing_class_goes_and_new_rows_mount_compact() {
    // Given, When
    let (ours, roots, added) = class_given_and_taken(true);
    let (theirs, _, _) = class_given_and_taken(false);

    // Then: the first row ordinary still, its peers and the new row
    // compact, the scene as with selection off
    let counts = ours.compact_counts();
    assert_eq!(
        (counts.mounted, counts.invalidated, counts.live),
        (ROWS + 1, 1, ROWS),
        "counts\n{FIX}"
    );
    let compact = ours.compact_root_ids();
    assert!(
        !compact.contains(&roots[0]),
        "the first row stays ordinary\n{FIX}"
    );
    assert!(compact.contains(&added), "the new row is compact\n{FIX}");
    assert_eq!(scene(&ours), scene(&theirs), "scene\n{FIX}");
}

#[test]
fn removing_a_row_made_ordinary_and_a_compact_peer_frees_their_ids() {
    // Given
    let (mut doc, roots, _) = class_given_and_taken(true);
    let ordinary = [roots[0], doc.children(roots[0])[0]];
    let compact = [roots[1], reserved_ids(&doc, roots[1])[0]];
    let reserved = doc.arena.reserved();

    // When
    doc.remove(roots[0]);
    doc.remove(roots[1]);
    doc.update(viewport()).expect("the removals' update");

    // Then: every id of both rows freed, one reserved id fewer
    for node in ordinary.into_iter().chain(compact) {
        assert!(!doc.arena.contains(node), "{node:?} is freed\n{FIX}");
    }
    assert_eq!(doc.arena.reserved(), reserved - 1, "reserved ids\n{FIX}");
}
