//! A layout-hinted site that also carries the hover-fill hint, with its
//! `:hover` rule present, keeps its layout reuse across a parent resize.
use taffy::RunMode;
use vapors_dom::{Dom, NodeId, StyleKey, Winners};

use super::lane_page::{VIEWPORT, element, page};
use crate::{Document, update::Viewport};

static ROW: StyleKey = StyleKey {
    site: "hover_hint.wisp:1:1",
    scope: None,
    tag: "div",
    classes: &["row"],
    toggles: &[],
    style: None,
    attributes: &[],
    bound: &[],
    winners: Winners::Unanalysed,
};

fn hinted_page(css: &str, build: impl FnOnce(&mut Document, NodeId)) -> (Document, NodeId) {
    let mut site = None;
    let doc = page(css, |doc, root| {
        let parent = element(doc, root, "parent", None);
        let row = if css.contains("baseline") {
            doc.create_baseline_text_row(&ROW)
        } else {
            doc.create_fixed_text_element(&ROW)
        };
        doc.hint_hover_fill(row);
        doc.append(parent, row);
        build(doc, row);
        site = Some(row);
    });
    (doc, site.unwrap())
}

fn resize(doc: &mut Document, width: f32) {
    doc.update(Viewport { width, ..VIEWPORT }).unwrap();
}

#[test]
fn a_hover_hinted_fixed_text_site_reuses_its_final_answer_when_its_parent_resizes() {
    // Given
    let css = ".parent { display:flex; } .row { flex:none; display:flex; width:36px; height:36px; } .row:hover { background-color:red; }";
    let (mut doc, row) = hinted_page(css, |doc, row| {
        let text = doc.create_text("AB");
        doc.append(row, text);
    });
    let slot = doc.boxes.slot_of(row).unwrap();
    let finals = |doc: &Document| {
        let asked = &doc.boxes.placed.boxes[slot].asked;
        asked
            .iter()
            .filter(|a| a.input.run_mode == RunMode::PerformLayout)
            .count()
    };
    // When
    resize(&mut doc, 225.5);
    // Then
    assert_eq!(finals(&doc), 1, "the fixed text answer was laid out again");
    assert!(doc.hover_fill_sites.contains(&row));
}

#[test]
fn a_hover_hinted_baseline_row_reuses_its_labels_when_its_parent_resizes() {
    // Given
    let css = ".row { display:flex; align-items:baseline; gap:8px; height:30px; } .row > div { line-height:20px; } .row:hover { background-color:red; }";
    let (mut doc, row) = hinted_page(css, |doc, row| {
        element(doc, row, "name", Some("Ada Lovelace"));
        element(doc, row, "detail", Some("second item"));
    });
    // When
    resize(&mut doc, 280.);
    // Then
    let slot = doc.boxes.slot_of(row).unwrap();
    assert!(
        doc.boxes.placed.boxes[slot].baseline_row_reused,
        "the baseline row was laid out again"
    );
    assert!(doc.hover_fill_sites.contains(&row));
}
