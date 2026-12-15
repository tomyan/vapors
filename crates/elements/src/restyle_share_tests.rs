//! The oracle: a keyed element whose own data disagrees with its key
//! (forged here by writing the arena directly, as no call can) takes
//! a shared style its own style differs from, and the debug check
//! names the template site.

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

/// Two keyed rows under the body, styled once so the share table holds
/// their style.
fn two_rows() -> (Document, [NodeId; 2]) {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_style(vapors_dom::CompiledSheet::for_tests(
        "vapors-perf/ui/mount_row.wisp",
        ".row { color: rgb(1 2 3); } .other { color: rgb(4 5 6); }",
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
#[should_panic(
    expected = "the share key (restyle_share.rs) misses an input of a selector that reaches <div> at crates/perf/ui/mount_row.wisp:14"
)]
fn a_shared_style_that_differs_from_the_elements_own_names_the_site() {
    // Given: the second row's class forged against its key
    let (mut doc, rows) = two_rows();
    let element = doc
        .arena
        .get_mut(rows[1], "forge")
        .element_mut()
        .expect("an element");
    element.attributes.set("class", "other".to_owned());
    doc.mark_changed(rows[1]);

    // When: it is restyled and takes the first row's style
    doc.update(viewport()).expect("updates");
}

static BAR: StyleKey = StyleKey {
    site: "crates/perf/ui/mount_row.wisp:20",
    scope: Some("vapors-perf/ui/mount_row.wisp"),
    tag: "div",
    classes: &["bar"],
    toggles: &[],
    attributes: &[],
    style: None,
    bound: &[vapors_dom::BoundProperty::Height],
    winners: vapors_dom::Winners::Unanalysed,
};

/// The owned share keys made, and the styles shared, in the update that
/// styles keyed bars bound to each of `heights` px.
fn styling_bars(heights: &[f32]) -> (usize, usize) {
    use vapors_dom::{BoundProperty, BoundValue};
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_style(vapors_dom::CompiledSheet::for_tests(
        "vapors-perf/ui/mount_row.wisp",
        ".bar { color: rgb(1 2 3); }",
    ));
    let body = doc.body();
    for &height in heights {
        let bar = doc.create_keyed_element(&BAR);
        doc.bind_style(bar, BoundProperty::Height, BoundValue::Length(height));
        doc.append(body, bar);
    }
    let before = crate::style::keys_owned();
    doc.update(viewport()).expect("updates");
    let owned = crate::style::keys_owned() - before;
    (owned, doc.update_counts().styles_shared)
}

#[test]
fn bars_bound_to_one_value_share_a_style_with_no_owned_key_made_after_the_first() {
    // When: twenty bars bound to 4 px, and one
    let ((twenty, shared), (one, _)) = (styling_bars(&[4.0; 20]), styling_bars(&[4.0]));

    // Then: nineteen took the first bar's style, and looking it up made
    // no owned key: the one made keeps the first bar's
    assert_eq!(shared, 19);
    assert_eq!((twenty, one), (1, 1));
}

#[test]
fn bars_bound_to_different_values_do_not_share() {
    // When: two bars bound to 4 px and 6 px
    let (_, shared) = styling_bars(&[4.0, 6.0]);

    // Then
    assert_eq!(shared, 0);
}
