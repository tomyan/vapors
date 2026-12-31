//! A compact row refused by layout after the style pass admitted it, by
//! the release path (`layout/region_build.rs` `node_free_root`,
//! `update_late.rs`): the update is refused naming the row, nothing is
//! painted, the row is made ordinary and counted, and the next update
//! succeeds. The style pass and layout ask the same verdict, so no page
//! reaches this: a test injection makes layout refuse one root.

use vapors_dom::{Dom, NodeId};

use super::selected_page::{FIX, ROWS, page, viewport};
use crate::layout::region::build::refuse_late_for_tests;

/// Layout refuses `root` late until dropped. Every build that asks of
/// `root` meets it, the debug fresh check's included: should the update
/// keep `root`'s box (no box build asks of it) and the fresh check build
/// it, that check's cell panics undrained. Each test here injects for an
/// update that builds `root`'s box, and none keeps it.
struct Injected;

impl Injected {
    fn refusing(root: NodeId) -> Self {
        refuse_late_for_tests(Some(root));
        Self
    }
}

impl Drop for Injected {
    fn drop(&mut self) {
        refuse_late_for_tests(None);
    }
}

#[test]
fn a_row_layout_refuses_late_refuses_the_update_naming_it_and_paints_nothing() {
    // Given: a selected page, its first row refused by layout
    let (mut doc, roots) = page("", true);
    let refused = {
        let _injected = Injected::refusing(roots[0]);

        // When
        doc.update(viewport())
            .map(|_| ())
            .expect_err("the update is refused")
    };

    // Then
    let message = format!("{refused:?}");
    assert!(
        message.contains(&format!("{:?}", roots[0])),
        "names the row: {message}\n{FIX}"
    );
    assert!(
        message.contains("refused late"),
        "says why: {message}\n{FIX}"
    );
    assert!(doc.painted().is_none(), "nothing painted\n{FIX}");
    assert_eq!(doc.compact_counts().late_refusals, 1, "counted\n{FIX}");
}

#[test]
fn the_update_after_a_late_refusal_succeeds_with_the_row_ordinary() {
    // Given: a selected page whose first row layout refused late
    let (mut doc, roots) = page("", true);
    {
        let _injected = Injected::refusing(roots[0]);
        let refused = doc.update(viewport()).map(|_| ());
        assert!(refused.is_err(), "the first update is refused");
    }

    // When
    doc.update(viewport()).expect("the next update succeeds");

    // Then
    let counts = doc.compact_counts();
    assert!(!doc.is_node_free(roots[0]), "the row is ordinary\n{FIX}");
    assert_eq!((counts.live, counts.late_refusals), (ROWS - 1, 1), "{FIX}");
}

#[test]
fn a_late_refusal_after_a_paint_drops_the_paint_and_the_next_update_succeeds() {
    // Given: a selected page painted once
    let (mut doc, roots) = page("", true);
    doc.update(viewport()).expect("the page updates");

    // When: its first row's box built again, layout refusing it
    {
        let _injected = Injected::refusing(roots[0]);
        doc.set_attribute(roots[0], "data-note", "1");
        let refused = doc.update(viewport()).map(|_| ());
        assert!(refused.is_err(), "the update is refused\n{FIX}");
    }

    // Then
    assert!(doc.painted().is_none(), "the last paint is dropped\n{FIX}");
    doc.update(viewport()).expect("the next update succeeds");
    assert!(!doc.is_node_free(roots[0]), "the row is ordinary\n{FIX}");
}

#[test]
#[should_panic(expected = "does not hand them to the update")]
fn a_build_dropping_a_late_refusal_unhandled_panics() {
    // Given: a build other than the update's box build, and a root
    let built = crate::layout::region::nested::GuardBuilt::default();
    let (_, roots) = page("", true);

    // When: a root refused late in it, never drained
    built.refuse_late(roots[0], "a test".to_owned());

    // Then: dropping it panics
    drop(built);
}
