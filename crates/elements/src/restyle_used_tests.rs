//! Keyed rows with one computed style share one used style; a row
//! forged into a gpu-surface (by writing the arena, as no call can)
//! derives its own; and the oracle: a used style the table holds
//! that differs from the one an element derives (forged in the table)
//! names the template site and the field.

use std::rc::Rc;

use vapors_dom::{Dom, NodeId, StyleKey};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::update::Viewport;

static ROW: StyleKey = StyleKey {
    site: "crates/perf/ui/mount_row.wisp:14",
    scope: Some("vapors-perf/ui/mount_row.wisp"),
    tag: "div",
    classes: &["row"],
    toggles: &[],
    attributes: &[],
    style: None,
    bound: &[],
    winners: vapors_dom::Winners::Unanalysed,
};

fn viewport() -> Viewport {
    Viewport {
        width: 100.0,
        height: 100.0,
        scale: 1.0,
    }
}

/// Two keyed rows under the body, styled once so the tables hold their
/// styles.
fn two_rows() -> (Document, [NodeId; 2]) {
    rows_styled(".row { color: rgb(1 2 3); }")
}

/// The same, with `css` under the rows' scope.
fn rows_styled(css: &str) -> (Document, [NodeId; 2]) {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_style(vapors_dom::CompiledSheet::for_tests(
        "vapors-perf/ui/mount_row.wisp",
        css,
    ));
    let body = doc.body();
    let rows = [(); 2].map(|()| {
        let row = doc.create_keyed_element(&ROW);
        doc.append(body, row);
        row
    });
    doc.update(viewport()).expect("updates");
    (doc, rows)
}

#[test]
fn rows_with_one_computed_style_hold_one_used_style() {
    // When
    let (doc, rows) = two_rows();

    // Then
    let used = &doc.kept.as_ref().expect("updated").used;
    assert!(Rc::ptr_eq(&used[&rows[0]], &used[&rows[1]]));
}

/// Pins the `surface` bit of the key only. The other place bits cannot
/// be told apart in a document calls can make: `flex_item` and
/// `in_inline` follow from the parent's `Used`, already in the key;
/// `to_viewport` differs only for the unkeyed root and body; and
/// `text_like_field` follows from the tag and `type`, both in the share
/// key. Even `surface` needs the forged tag.
#[test]
fn a_row_whose_place_differs_derives_its_own_used_style() {
    // Given: padded rows, the second forged into a gpu-surface, whose
    // computed style is a div's (ua.css) and which refuses padding
    let (mut doc, rows) = rows_styled(".row { padding: 4px; }");
    let element = doc.arena.get_mut(rows[1], "forge").element_mut();
    element.expect("an element").tag = "gpu-surface".to_owned();
    doc.mark_changed(rows[1]);

    // When
    let Err(errors) = doc.update(viewport()) else {
        panic!("the surface's padding was not refused");
    };

    // Then: the surface bit of the key kept it from the row's used style
    let errors: Vec<String> = errors.iter().map(ToString::to_string).collect();
    assert!(
        errors.iter().any(|e| e.contains("pads a gpu-surface")),
        "{errors:?}"
    );
}

#[test]
#[should_panic(
    expected = "differs from its own: field `visible`; the used-style key (style/used_share.rs) misses an input of the derivation for <div> at crates/perf/ui/mount_row.wisp:14"
)]
fn a_shared_used_style_that_differs_from_the_elements_own_names_the_site_and_field() {
    // Given: the table's used style forged hidden
    let (mut doc, rows) = two_rows();
    let kept = doc.kept.as_mut().expect("updated");
    kept.shared.used.forge(|used| used.visible = false);
    doc.mark_changed(rows[0]);

    // When: the row is restyled and takes the forged used style
    doc.update(viewport()).expect("updates");
}

#[test]
fn removing_the_last_hover_site_stops_tracking_later_paints() {
    // Given
    let (mut doc, [group, sibling]) = two_rows();
    let hint = doc.create_keyed_element(&ROW);
    doc.hint_hover_fill(hint);
    doc.append(group, hint);
    doc.update(viewport()).expect("paint with a hover site");
    assert!(doc.has_hover_fill_sites());
    assert!(doc.hover_fill_sites.contains(&hint));

    // When
    doc.remove(group);
    let text = doc.create_text("remaining row");
    doc.append(sibling, text);
    doc.update(viewport())
        .expect("paint the remaining ordinary row");

    // Then
    assert!(!doc.has_hover_fill_sites());
    assert!(!doc.painted().unwrap().can_retain_hover_backing());
}

#[test]
fn moving_a_hover_site_through_a_detached_parent_preserves_the_hint() {
    // Given
    let (mut doc, [group, _]) = two_rows();
    let hint = doc.create_keyed_element(&ROW);
    doc.hint_hover_fill(hint);
    doc.append(group, hint);
    let detached = doc.create_element("div");

    // When
    doc.append(detached, hint);
    let body = doc.body();
    doc.append(body, detached);

    // Then
    assert!(doc.hover_fill_sites.contains(&hint));
}

#[test]
fn freeing_the_hovered_hover_site_paints_untracked_while_another_site_remains() {
    // Given: a hinted row in each group, the first one hovered
    let (mut doc, [group, sibling]) = two_rows();
    let [hovered, other] = [group, sibling].map(|parent| {
        let hint = doc.create_keyed_element(&ROW);
        doc.hint_hover_fill(hint);
        doc.append(parent, hint);
        hint
    });
    doc.update(viewport()).expect("paint with two hover sites");
    doc.pointer.hovered = Some(hovered);

    // When: the hovered row is freed before the hover is tested again
    doc.remove(group);
    doc.update(viewport())
        .expect("paint after the hovered row is freed");

    // Then
    assert!(doc.hover_fill_sites.contains(&other));
    assert_eq!(doc.painted().unwrap().paint_epoch(), None);
}
