//! Exercise the normal document, flex layout and cache through two parent widths.
use taffy::RunMode;
use vapors_dom::{Dom, StyleKey, Winners};

use super::lane_page::element;

static LABEL: StyleKey = StyleKey {
    site: "fixed_text.wisp:1:1",
    scope: None,
    tag: "div",
    classes: &["label"],
    toggles: &[],
    style: None,
    attributes: &[],
    bound: &[],
    winners: Winners::Unanalysed,
};

/// A label that fails the width-free proof (a percentage padding, which
/// it resolves against the parent size itself), the
/// control that must still be laid out again on a parent resize.
static WIDE: StyleKey = StyleKey {
    site: "fixed_text.wisp:2:1",
    scope: None,
    tag: "div",
    classes: &["wide"],
    toggles: &[],
    style: None,
    attributes: &[],
    bound: &[],
    winners: Winners::Unanalysed,
};

/// A flex row holding one label made by `make` from `key`, with text.
fn label_page(
    make: fn(&mut crate::Document, &'static StyleKey) -> vapors_dom::NodeId,
    key: &'static StyleKey,
) -> impl Fn(&mut crate::Document, vapors_dom::NodeId) {
    move |doc, root| {
        let row = element(doc, root, "parent", None);
        let child = make(doc, key);
        let text = doc.create_text("AB");
        doc.append(child, text);
        doc.append(row, child);
    }
}

#[test]
fn a_definite_size_label_reuses_its_final_answer_on_a_parent_resize_hinted_or_not() {
    // Given: a 36 x 36 flex: none label, hinted or not (width-free either way:
    // layout/width_free.rs), and a control that fails the proof
    let css = ".parent { display:flex; } .label { flex:none; display:flex; width:36px; height:36px; } \
        .wide { flex:none; display:flex; padding-left:10%; height:36px; }";
    let hinted: fn(&mut crate::Document, &'static StyleKey) -> vapors_dom::NodeId =
        |doc, key| doc.create_fixed_text_element(key);
    let unhinted: fn(&mut crate::Document, &'static StyleKey) -> vapors_dom::NodeId =
        |doc, key| doc.create_keyed_element(key);
    for (what, make, key, relaid) in [
        ("hinted", hinted, &LABEL, false),
        ("unhinted", unhinted, &LABEL, false),
        ("unhinted 10% padding control", unhinted, &WIDE, true),
    ] {
        let build = label_page(make, key);
        let mut doc = super::width_free_page::page(css, 300.0, &build);
        let label = |doc: &crate::Document| doc.children(doc.children(doc.body())[0])[0];
        let before = super::width_free_page::finals(&doc, label(&doc));
        // When
        doc.update(super::width_free_page::at(225.5)).unwrap();
        // Then: a final layout asked again is recorded as a new way
        super::width_free_page::assert_as_fresh(&doc, css, 225.5, &build, what);
        let after = super::width_free_page::finals(&doc, label(&doc));
        assert_eq!(
            after > before,
            relaid,
            "{what}: final layouts {before} -> {after}"
        );
    }
}

#[test]
fn a_final_answer_requires_two_definite_imposed_dimensions_matching_the_style() {
    // Given
    use super::fixed_text::cache_key;
    use taffy::{Dimension, LayoutInput, Size, Style};
    let style: Style = Style {
        size: Size {
            width: Dimension::length(36.),
            height: Dimension::length(36.),
        },
        ..Style::default()
    };
    let known = Size {
        width: Some(36.),
        height: Some(36.),
    };
    let input = LayoutInput {
        run_mode: RunMode::PerformLayout,
        known_dimensions: known,
        parent_size: Size {
            width: Some(279.),
            height: Some(60.),
        },
        ..LayoutInput::HIDDEN
    };
    // When / Then
    assert_eq!(cache_key(true, &style, &input).parent_size, Size::NONE);
    for (width, height, definite_width, definite_height) in [
        (None, Some(36.), true, true),
        (Some(36.), None, true, true),
        (Some(36.), Some(35.), true, true),
        (Some(36.), Some(36.), false, true),
        (Some(36.), Some(36.), true, false),
    ] {
        let changed = LayoutInput {
            known_dimensions: Size { width, height },
            known_dimensions_are_definite: Size {
                width: definite_width,
                height: definite_height,
            },
            ..input
        };
        assert_eq!(cache_key(true, &style, &changed), changed);
    }
    let measure = LayoutInput {
        run_mode: RunMode::ComputeSize,
        ..input
    };
    assert_eq!(cache_key(true, &style, &measure), measure);
}
