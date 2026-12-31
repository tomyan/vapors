//! A compact row's member answers every attribute as its node would,
//! from key texts the document shares: each test asks the page with
//! selection on what it asks the same page with selection off.

use vapors_dom::NodeId;

use super::shared_answers::{answers, elements};
use super::shared_page::{ELEMENTS, FIX, KEYS, PLAIN, ROWS, mount, page, pages};
use crate::attributes::Attributes;
use crate::document::Document;
use crate::update::Viewport;

fn viewport() -> Viewport {
    Viewport {
        width: 200.0,
        height: 100.0,
        scale: 1.0,
    }
}

/// The attributes the compact row at `root` composed for template
/// element `index` at its first query.
fn composed(doc: &Document, root: NodeId, index: usize) -> &Attributes {
    let node = doc.arena.get(root, "the shared-text tests");
    let instance = node.node_free_instance().expect("a compact row");
    let views = instance.views.get().expect("queried before it is read");
    &views[index]
        .as_ref()
        .expect("a template element")
        .attributes
}

fn assert_answers_alike(
    (compact, roots): &(Document, Vec<NodeId>),
    (ordinary, controls): &(Document, Vec<NodeId>),
) {
    for (at, (&root, &control)) in roots.iter().zip(controls).enumerate() {
        assert_eq!(
            answers(compact, root),
            answers(ordinary, control),
            "row {at}'s attributes with selection on (left) and off (right)\n{FIX}"
        );
    }
}

#[test]
fn two_rows_queried_share_each_key_text_and_share_it_with_a_node_of_the_key() {
    // Given
    let (mut doc, roots) = page(true);
    let plains: Vec<NodeId> = roots.iter().map(|&root| elements(&doc, root)[2]).collect();

    // When: the first two rows are queried, and a node of the key is made
    assert_eq!(doc.attribute(plains[0], "class"), Some("plain"));
    assert_eq!(doc.attribute(plains[1], "class"), Some("plain"));
    let fourth_cell = elements(&doc, roots[3])[1];
    assert_eq!(
        doc.attribute(fourth_cell, "class"),
        Some("cell tall hot dim")
    );
    let node = vapors_dom::Dom::create_keyed_element(&mut doc, &PLAIN);

    // Then: one text each, not a copy a row
    let (first, second) = (composed(&doc, roots[0], 2), composed(&doc, roots[1], 2));
    let made = doc.arena.get(node, "the shared-text tests").element();
    let made = &made.expect("an element").attributes;
    for name in [vapors_dom::SCOPE_ATTRIBUTE, "class", "style"] {
        assert!(
            first.shares(second, name),
            "two queried rows hold a copy each of the key's {name}\n{FIX}"
        );
        assert!(
            first.shares(made, name),
            "a queried row and a node of the key hold a copy each of {name}\n{FIX}"
        );
    }
    // a bound cell's scope is the key's; its class and style are its own
    let (first, second) = (composed(&doc, roots[1], 1), composed(&doc, roots[3], 1));
    assert!(
        first.shares(second, vapors_dom::SCOPE_ATTRIBUTE),
        "two rows' cells hold a copy each of the scope\n{FIX}"
    );
    assert!(
        !first.shares(second, "style"),
        "two rows' cells share a style, though each binds its own width\n{FIX}"
    );
}

#[test]
fn every_attribute_answer_is_the_ordinary_mount_s_before_the_first_update() {
    // Given, When
    let (compact, ordinary) = pages();

    // Then
    assert_answers_alike(&compact, &ordinary);
    assert!(
        compact.1.iter().all(|&root| compact.0.is_node_free(root)),
        "a query made a row ordinary\n{FIX}"
    );
}

#[test]
fn every_attribute_answer_is_the_ordinary_mount_s_after_an_update() {
    // Given
    let (mut compact, mut ordinary) = pages();

    // When
    compact
        .0
        .update(viewport())
        .expect("the compact page lays out");
    ordinary
        .0
        .update(viewport())
        .expect("the ordinary page lays out");

    // Then
    assert_answers_alike(&compact, &ordinary);
    assert!(
        compact.1.iter().all(|&root| compact.0.is_node_free(root)),
        "a row of the page did not stay compact, so this test asked nodes\n{FIX}"
    );
}

#[test]
fn each_toggle_combination_composes_the_class_the_ordinary_mount_does() {
    // Given
    let ((compact, roots), (ordinary, controls)) = pages();
    let expected = [
        "cell tall",
        "cell tall hot",
        "cell tall dim",
        "cell tall hot dim",
    ];

    for (at, class) in expected.into_iter().enumerate() {
        // When
        let cell = elements(&compact, roots[at])[1];
        let control = elements(&ordinary, controls[at])[1];

        // Then
        assert_eq!(
            compact.attribute(cell, "class"),
            Some(class),
            "row {at}'s cell\n{FIX}"
        );
        assert_eq!(
            ordinary.attribute(control, "class"),
            Some(class),
            "row {at}'s control cell\n{FIX}"
        );
    }
}

#[test]
fn each_row_answers_its_own_bindings_and_the_key_s_literal_style() {
    // Given
    let ((compact, roots), (ordinary, controls)) = pages();

    for (at, values) in ROWS.iter().enumerate() {
        // When
        let cell = elements(&compact, roots[at])[1];
        let control = elements(&ordinary, controls[at])[1];
        let style = compact
            .attribute(cell, "style")
            .expect("a bound cell has a style");

        // Then
        assert_eq!(
            Some(style),
            ordinary.attribute(control, "style"),
            "row {at}'s style\n{FIX}"
        );
        let width = format!("width: {}px", values.width);
        assert!(
            style.starts_with("height: 10px; ") && style.contains(&width),
            "row {at}'s style is {style:?}, without its literal style and {width}\n{FIX}"
        );
        let plain = elements(&compact, roots[at])[2];
        assert_eq!(
            compact.attribute(plain, "style"),
            Some("height: 4px"),
            "row {at}'s plain member answers another style than its key's\n{FIX}"
        );
    }
}

#[test]
fn querying_more_rows_keeps_one_list_a_key() {
    // Given
    let (mut doc, roots) = page(true);

    // When: one row is queried
    answers(&doc, roots[0]);
    let after_one = doc.keyed_texts.kept();

    // Then
    assert_eq!(
        after_one, KEYS,
        "one queried row keeps a list for each of its keys\n{FIX}"
    );

    // When: every row is, and 50 more mounted and queried
    for at in 0..50 {
        let root = mount(&mut doc, ROWS[at % ROWS.len()]);
        answers(&doc, root);
    }
    for &root in &roots {
        answers(&doc, root);
    }

    // Then
    assert_eq!(
        doc.keyed_texts.kept(),
        KEYS,
        "the kept lists grew with the rows queried\n{FIX}"
    );
    assert_eq!(elements(&doc, roots[3]).len(), ELEMENTS);
}
