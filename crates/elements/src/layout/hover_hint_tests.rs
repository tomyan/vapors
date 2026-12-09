//! A layout-hinted site that also carries the hover-fill hint keeps its
//! layout reuse across a parent resize while the pointer hovers it.
use std::{cell::RefCell, rc::Rc};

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

type Create = fn(&mut Document, &'static StyleKey) -> NodeId;

/// A page whose `.row`, made by `create` and hinted when `hint`, is
/// hovered and laid out again at the same width.
fn hovered_page(
    css: &str,
    (create, hint): (Create, bool),
    children: impl FnOnce(&mut Document, NodeId),
) -> (Rc<RefCell<Document>>, NodeId) {
    let mut site = None;
    let doc = page(css, |doc, root| {
        let parent = element(doc, root, "parent", None);
        let row = create(doc, &ROW);
        if hint {
            doc.hint_hover_fill(row);
        }
        doc.append(parent, row);
        children(doc, row);
        site = Some(row);
    });
    let (doc, row) = (Rc::new(RefCell::new(doc)), site.unwrap());
    let b = doc.borrow().painted().unwrap().border_box(row).unwrap();
    Document::pointer_moved(&doc, [b.x + 1., b.y + 1.]);
    doc.borrow_mut().update(VIEWPORT).unwrap();
    let hovered = doc.borrow().pointer.hovered;
    assert!(
        hovered.is_some_and(|h| h == row || doc.borrow().parent(h) == Some(row)),
        "the row is hovered"
    );
    assert_eq!(doc.borrow().hovered_fill_site(), hint.then_some(row));
    (doc, row)
}

fn resize(doc: &Rc<RefCell<Document>>, width: f32) {
    doc.borrow_mut()
        .update(Viewport { width, ..VIEWPORT })
        .unwrap();
}

#[test]
fn a_hovered_fixed_text_site_with_the_hover_hint_reuses_its_final_answer_when_its_parent_resizes() {
    // Given
    let css = ".parent { display:flex; } .row { flex:none; display:flex; width:36px; height:36px; } .row:hover { background-color:red; }";
    let (doc, row) = hovered_page(
        css,
        (Document::create_fixed_text_element, true),
        |doc, row| {
            let text = doc.create_text("AB");
            doc.append(row, text);
        },
    );
    let finals = || {
        let d = doc.borrow();
        let asked = &d.boxes.placed.boxes[d.boxes.slot_of(row).unwrap()].asked;
        asked
            .iter()
            .filter(|a| a.input.run_mode == RunMode::PerformLayout)
            .count()
    };
    let before = finals();
    // When
    resize(&doc, 225.5);
    // Then
    assert_eq!(finals(), before, "the fixed text answer was laid out again");
}

/// Lays the hovered baseline row out at two narrower widths: whether
/// each resize reused its labels, and the boxes each laid out.
fn baseline_resizes(hint: bool) -> [(bool, usize); 2] {
    let css = ".row { display:flex; align-items:baseline; gap:8px; height:30px; } .row > div { line-height:20px; } .row:hover { background-color:red; }";
    let create = (Document::create_baseline_text_row as Create, hint);
    let (doc, row) = hovered_page(css, create, |doc, row| {
        element(doc, row, "name", Some("Ada Lovelace"));
        element(doc, row, "detail", Some("second item"));
    });
    [280., 270.].map(|width| {
        resize(&doc, width);
        let d = doc.borrow();
        let slot = d.boxes.slot_of(row).unwrap();
        let reused = d.boxes.placed.boxes[slot].baseline_row_reused;
        (reused, d.update_counts().boxes_laid_out)
    })
}

#[test]
fn the_hover_hint_changes_no_layout_work_of_a_hovered_baseline_row() {
    // Given / When
    let hinted = baseline_resizes(true);
    let unhinted = baseline_resizes(false);
    // Then: the resize after the hover restyle lays the row out (as
    // without the hint, #682), and the next reuses its labels.
    assert_eq!(hinted, unhinted);
    assert!(
        hinted[1].0,
        "the baseline row was laid out again: {hinted:?}"
    );
}
