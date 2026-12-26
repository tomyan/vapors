//! State that changed after a record or an update took it: a record
//! whose root's slot is not the one the root has now is refused by the
//! check, and an element that had a style under a `display: none`
//! parent, moved under the root after the last update, has no box though
//! its style shows it (`Unplaced`).

use vapors_dom::{Dom, NodeId as DomNode};

use super::{Mismatch, Refused};
use crate::layout::lane_page::{element, page};

/// Where a failure here points, and how to rerun it.
const FIX: &str = "see crates/elements/src/layout/region.rs; reproduce: cargo nextest run -p vapors-elements layout::region";

const CSS: &str = ".root { width: 200px } .a { height: 20px } .gone { display: none }";

#[test]
fn the_check_refuses_a_record_whose_root_slot_is_stale() {
    // Given: a record for the root, its root's slot changed
    let mut built = None;
    let doc = page(CSS, |doc, body| {
        let root = element(doc, body, "root", None);
        element(doc, root, "a", Some("one"));
        built = Some(root);
    });
    let root = built.expect("built");
    let mut record = doc.region_record(root).expect("a region");
    record.root_slot += 1;

    // When
    let checked = doc.region_check(root, &record);

    // Then: the same root, but the framing rule would ask another lane
    assert_eq!(checked, Err(Mismatch::Root), "{FIX}");
}

#[test]
fn a_child_of_a_hidden_parent_moved_under_the_root_before_an_update_is_unplaced() {
    // Given: div.root > div.a, and div.gone (display: none) > div.a,
    // laid out; the hidden parent's child then moved under the root,
    // the document not updated since
    let mut built = None;
    let mut doc = page(CSS, |doc, body: DomNode| {
        let root = element(doc, body, "root", None);
        element(doc, root, "a", Some("one"));
        let gone = element(doc, body, "gone", None);
        let kid = element(doc, gone, "a", Some("two"));
        built = Some((root, kid));
    });
    let (root, kid) = built.expect("built");
    doc.append(root, kid);

    // When / Then: it has no box, and its style is not display: none
    assert_eq!(
        doc.region_record(root),
        Err(Refused::Unplaced(kid)),
        "{FIX}"
    );
}
