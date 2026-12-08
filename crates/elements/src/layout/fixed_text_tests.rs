//! Exercise the normal document, flex layout and cache through two parent widths.
use taffy::RunMode;
use vapors_dom::{Dom, StyleKey, Winners};

use super::lane_page::{VIEWPORT, element, page};
use crate::update::Viewport;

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

#[test]
fn only_a_hinted_fixed_text_site_reuses_the_final_answer_when_its_parent_resizes() {
    // Given
    let css =
        ".parent { display:flex; } .label { flex:none; display:flex; width:36px; height:36px; }";
    for hinted in [false, true] {
        let mut label = None;
        let mut doc = page(css, |doc, root| {
            let row = element(doc, root, "parent", None);
            let child = if hinted {
                doc.create_fixed_text_element(&LABEL)
            } else {
                doc.create_keyed_element(&LABEL)
            };
            let text = doc.create_text("AB");
            doc.append(child, text);
            doc.append(row, child);
            label = Some(child);
        });
        let slot = doc.boxes.slot_of(label.unwrap()).unwrap();
        let finals = |doc: &crate::Document| {
            doc.boxes.placed.boxes[slot]
                .asked
                .iter()
                .filter(|a| a.input.run_mode == RunMode::PerformLayout)
                .count()
        };
        assert_eq!(finals(&doc), 1);
        // When
        doc.update(Viewport {
            width: 225.5,
            ..VIEWPORT
        })
        .unwrap();
        // Then: distinct final cache misses are recorded with their original requests.
        assert_eq!(finals(&doc), if hinted { 1 } else { 2 }, "hinted={hinted}");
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
