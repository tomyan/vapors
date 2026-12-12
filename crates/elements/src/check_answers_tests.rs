//! Tree-check answers kept per template: rows of one key are checked
//! once, and every input that can differ within a key still refuses.

use vapors_dom::{Dom, NodeId, StyleKey};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::error::ElementError;
use crate::update::Viewport;

static ROW: StyleKey = StyleKey {
    site: "crates/perf/ui/answer_row.wisp:3",
    scope: Some("vapors-perf/ui/answer_row.wisp"),
    tag: "div",
    classes: &["row"],
    toggles: &[],
    attributes: &[],
    style: None,
    bound: &[vapors_dom::BoundProperty::Width],
    winners: vapors_dom::Winners::Unanalysed,
};

static SHAPE: StyleKey = StyleKey {
    site: "crates/perf/ui/answer_row.wisp:9",
    scope: Some("vapors-perf/ui/answer_row.wisp"),
    tag: "rect",
    classes: &[],
    toggles: &[],
    attributes: &[("width", "4"), ("height", "4")],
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

/// `n` rows of `key` under `parent`, before any update.
fn rows(doc: &mut Document, parent: NodeId, key: &'static StyleKey, n: usize) -> Vec<NodeId> {
    (0..n)
        .map(|_| {
            let row = doc.create_keyed_element(key);
            doc.append(parent, row);
            row
        })
        .collect()
}

/// A document holding three rows of `ROW` under the body, not updated.
fn three_rows() -> (Document, Vec<NodeId>) {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_style(vapors_dom::CompiledSheet::for_tests(
        "vapors-perf/ui/answer_row.wisp",
        ".row { height: 10px; }",
    ));
    let body = doc.body();
    let made = rows(&mut doc, body, &ROW, 3);
    (doc, made)
}

/// Writes attribute `name` on `node` as no call can for a keyed element
/// (`set_attribute` refuses `style` and presentation attributes there).
fn forge(doc: &mut Document, node: NodeId, name: &str, value: &str) {
    let element = doc
        .arena
        .get_mut(node, "forge")
        .element_mut()
        .expect("an element");
    element.attributes.insert(name.to_owned(), value.to_owned());
    doc.mark_changed(node);
    doc.checks.marked.insert(node);
}

fn refusals(doc: &mut Document) -> Vec<ElementError> {
    doc.update(viewport()).err().unwrap_or_default()
}

#[test]
fn rows_of_one_template_are_checked_once_and_the_answers_reused() {
    // Given
    let (mut doc, _) = three_rows();

    // When
    doc.update(viewport()).expect("updates");

    // Then: one fresh tree check and one fresh style check, two reuses of each
    assert_eq!(doc.check_answers.counts(), (1, 2, 1, 2));
}

#[test]
fn a_row_whose_style_text_differs_within_its_key_still_refuses() {
    // Given: three rows checked once, then one row's style text forged to fail to parse
    let (mut doc, made) = three_rows();
    doc.update(viewport()).expect("updates");
    forge(&mut doc, made[1], "style", "color: ;");

    // When
    let errors = refusals(&mut doc);

    // Then
    assert!(
        errors
            .iter()
            .any(|e| e.to_string().contains("its style attribute")),
        "expected the forged row's style attribute refused, got {errors:?}"
    );
}

#[test]
fn rows_with_different_parsing_style_texts_are_each_checked_fresh() {
    // Given: two rows bind different widths, so their style texts differ and both parse
    let (mut doc, made) = three_rows();
    let width = vapors_dom::BoundProperty::Width;
    doc.bind_style(made[0], width, vapors_dom::BoundValue::Length(10.0));
    doc.bind_style(made[1], width, vapors_dom::BoundValue::Length(20.0));

    // When
    doc.update(viewport()).expect("updates");

    // Then: the style answer is reused only for the row without style text
    let (_, _, style_fresh, style_reused) = doc.check_answers.counts();
    assert_eq!((style_fresh, style_reused), (3, 0));
}

#[test]
fn a_refused_call_on_one_row_of_a_key_still_refuses() {
    // Given: rows checked once, then a call the key refuses made on one
    let (mut doc, made) = three_rows();
    doc.update(viewport()).expect("updates");
    doc.set_attribute(made[2], "class", "other");

    // When
    let errors = refusals(&mut doc);

    // Then
    assert!(
        errors.iter().any(|e| matches!(e, ElementError::Refused(_))),
        "expected the refused set_attribute, got {errors:?}"
    );
}

#[test]
fn a_listener_on_one_row_of_a_key_still_refuses() {
    // Given: rows checked once, then a listener for an event never fired on one
    let (mut doc, made) = three_rows();
    doc.update(viewport()).expect("updates");
    doc.listen(made[1], "dragstart", Box::new(|_| {}));

    // When
    let errors = refusals(&mut doc);

    // Then
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, ElementError::UnfiredEvent(_))),
        "expected the unfired listener refused, got {errors:?}"
    );
}

#[test]
fn declaring_an_event_lifts_a_refusal_answered_before_it() {
    // Given: every row listens for an event never fired, and the update refuses
    let (mut doc, made) = three_rows();
    for &row in &made {
        doc.listen(row, "dragstart", Box::new(|_| {}));
    }
    assert!(
        !refusals(&mut doc).is_empty(),
        "the listeners refuse before the event is declared"
    );

    // When
    doc.declare_events(&["dragstart"]);

    // Then
    doc.update(viewport())
        .expect("the declared event's listeners no longer refuse");
}

#[test]
fn a_presentation_attribute_on_one_shape_of_a_key_still_refuses() {
    // Given: three keyed rects under an svg, checked once, then a percentage
    // stroke-width forged on one
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let flex = doc.create_element("div");
    doc.set_attribute(flex, "style", "display: flex");
    doc.append(body, flex);
    let svg = doc.create_element("svg");
    for (name, value) in [
        ("viewBox", "0 0 16 16"),
        ("width", "16"),
        ("height", "16"),
        ("aria-hidden", "true"),
    ] {
        doc.set_attribute(svg, name, value);
    }
    doc.append(flex, svg);
    let made = rows(&mut doc, svg, &SHAPE, 3);
    doc.update(viewport()).expect("updates");
    forge(&mut doc, made[1], "stroke-width", "50%");

    // When
    let errors = refusals(&mut doc);

    // Then
    assert!(
        errors
            .iter()
            .any(|e| e.to_string().contains("percentage stroke-width")),
        "expected the stroke-width refused, got {errors:?}"
    );
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "differs from a fresh check")]
fn a_debug_build_panics_when_a_kept_answer_differs_from_a_fresh_check() {
    // Given: rows checked once, then the kept tree answer forged to refuse
    let (mut doc, made) = three_rows();
    doc.update(viewport()).expect("updates");
    doc.check_answers.forge_tree_refuses(&ROW, true);
    doc.checks.marked.insert(made[0]);

    // When: a row is checked again and the forged answer reused
    let _ = doc.update(viewport());
}

#[test]
fn an_attribute_on_one_row_of_a_key_still_refuses() {
    // Given: rows checked once, then a positive tabindex on one
    let (mut doc, made) = three_rows();
    doc.update(viewport()).expect("updates");
    doc.set_attribute(made[0], "tabindex", "5");

    // When
    let errors = refusals(&mut doc);

    // Then
    assert!(
        errors
            .iter()
            .any(|e| e.to_string().contains("tabindex=\"5\"")),
        "expected the tabindex refused, got {errors:?}"
    );
}

#[test]
fn a_removed_row_whose_refusal_came_from_a_kept_answer_leaves_the_kept_checks() {
    // Given: two rows forged with one style text that does not parse, so
    // the second row's refusal is the first's kept answer
    let (mut doc, made) = three_rows();
    doc.update(viewport()).expect("updates");
    forge(&mut doc, made[0], "style", "color: ;");
    forge(&mut doc, made[1], "style", "color: ;");
    let reused_before = doc.check_answers.counts().3;
    assert!(!refusals(&mut doc).is_empty(), "the forged rows refuse");
    assert_eq!(
        doc.check_answers.counts().3 - reused_before,
        1,
        "one of the two rows takes the other's kept style answer"
    );
    for row in [made[0], made[1]] {
        assert!(
            doc.checks.style_attribute.contains(&row),
            "the kept checks hold each refusing row"
        );
    }

    // When: one refusing row is removed, then the other
    doc.remove(made[1]);
    let after_one: Vec<bool> = [made[0], made[1]]
        .map(|row| doc.checks.style_attribute.contains(&row))
        .to_vec();
    doc.remove(made[0]);

    // Then: each left the kept checks with its removal, and the page updates
    assert_eq!(after_one, [true, false]);
    assert_eq!(doc.checks.style_attribute.len(), 0);
    doc.update(viewport())
        .expect("the refusing rows left with their removal");
}
