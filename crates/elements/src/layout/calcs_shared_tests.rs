//! Keyed elements that share one computed style share the address of
//! each calc in it, which layout looks the calc up by: removing or
//! restyling one of them leaves the others' calcs to layout.

use vapors_dom::{Dom, NodeId, StyleKey, Winners};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::update::Viewport;

const SCOPE: &str = "vapors-elements/tests/shared_calc.wisp";

static ROW: StyleKey = StyleKey {
    site: "crates/elements/tests/shared_calc.wisp:1",
    scope: Some(SCOPE),
    tag: "div",
    classes: &["row"],
    toggles: &[],
    attributes: &[],
    style: None,
    bound: &[],
    winners: Winners::Unanalysed,
};

fn viewport(width: f32) -> Viewport {
    Viewport {
        width,
        height: 100.0,
        scale: 1.0,
    }
}

/// Two keyed rows under the body sharing one style whose width is a
/// calc with a % term, updated at 100 px wide.
fn two_rows() -> (Document, [NodeId; 2]) {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_style(vapors_dom::CompiledSheet::for_tests(
        SCOPE,
        ".row { width: calc(20% + 4px); height: 10px; }",
    ));
    let body = doc.body();
    let rows = [(); 2].map(|()| {
        let row = doc.create_keyed_element(&ROW);
        doc.append(body, row);
        row
    });
    assert_eq!(laid_out(&mut doc, 100.0), None);
    assert_eq!(
        doc.update_counts().styles_shared,
        1,
        "the rows share one style"
    );
    (doc, rows)
}

/// The update's errors at `width`, by `Debug`, or `None` when it laid out.
fn laid_out(doc: &mut Document, width: f32) -> Option<String> {
    doc.update(viewport(width))
        .err()
        .map(|errors| format!("{errors:?}"))
}

fn width_of(doc: &Document, node: NodeId) -> Option<f32> {
    let painted = doc.painted().expect("painted");
    painted.border_box(node).map(|rect| rect.width)
}

#[test]
fn either_row_removed_leaves_the_other_its_calc_at_the_next_layout() {
    for removed in [0, 1] {
        // Given
        let (mut doc, rows) = two_rows();

        // When: one row is removed, then the page is laid out at 150 px
        doc.remove(rows[removed]);
        let after_removal = laid_out(&mut doc, 100.0);
        let relaid = laid_out(&mut doc, 150.0);

        // Then: the other row's width is still its calc: 20% of the body's
        // 134 px (150 less its 8 px margins) + 4
        assert_eq!(
            (after_removal, relaid),
            (None, None),
            "row {removed} removed"
        );
        assert_eq!(
            width_of(&doc, rows[1 - removed]),
            Some(30.8),
            "row {removed} removed"
        );
    }
}

#[test]
fn a_row_restyled_into_the_shared_style_then_removed_leaves_the_other_its_calc() {
    // Given: the first row restyled, taking the shared style again
    let (mut doc, rows) = two_rows();
    doc.mark_changed(rows[0]);
    assert_eq!(laid_out(&mut doc, 100.0), None);
    assert_eq!(
        doc.update_counts().styles_shared,
        1,
        "it takes the shared style"
    );

    // When: it is removed, and the page laid out at 150 px
    doc.remove(rows[0]);
    let relaid = (laid_out(&mut doc, 100.0), laid_out(&mut doc, 150.0));

    // Then: the second keeps its calc; with it gone too, no calc is held
    assert_eq!(relaid, (None, None));
    assert_eq!(width_of(&doc, rows[1]), Some(30.8));
    doc.remove(rows[1]);
    assert_eq!(laid_out(&mut doc, 150.0), None);
    let calcs = &doc.kept.as_ref().expect("updated").calcs;
    assert!(calcs.by_handle.is_empty(), "the last owner took the handle");
}
