use std::rc::Rc;

use taffy::{Display, FlexDirection, Style};
use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use super::{run_style, same};
use crate::document::Document;
use crate::layout::LayoutBox;
use crate::update::Viewport;

const VIEWPORT: Viewport = Viewport {
    width: 200.0,
    height: 100.0,
    scale: 1.0,
};

#[test]
fn styles_are_the_same_when_shared_or_equal_and_not_when_they_differ() {
    // Given
    let shared = Rc::new(Style::default());
    let equal = Rc::new(Style::default());
    let other = Rc::new(Style {
        flex_grow: 1.0,
        ..Style::default()
    });

    // When, Then
    assert!(same(&shared, &Rc::clone(&shared)), "one Rc");
    assert!(same(&shared, &equal), "two equal styles");
    assert!(!same(&shared, &other), "two different styles");
}

/// `count` elements `tag` with `attributes`, in a flex row under body,
/// added after a first update and updated again: a list's inserted rows,
/// which take used styles kept from the first.
fn elements(tag: &str, attributes: &[(&str, &str)], count: usize) -> (Document, Vec<NodeId>) {
    let mut doc = Document::new(FontSystem::bundle_only());
    let row = doc.create_element("div");
    doc.set_attribute(row, "style", "display: flex");
    let body = doc.body();
    doc.append(body, row);
    let add = |doc: &mut Document| {
        let node = doc.create_element(tag);
        for (name, value) in attributes {
            doc.set_attribute(node, name, value);
        }
        doc.append(row, node);
        node
    };
    add(&mut doc);
    doc.update(VIEWPORT).expect("updates");
    let nodes = (0..count).map(|_| add(&mut doc)).collect();
    doc.update(VIEWPORT).expect("updates again");
    (doc, nodes)
}

fn box_of(doc: &Document, node: NodeId) -> &LayoutBox {
    let slot = doc.boxes.slot_of(node).expect("the element has a box");
    &doc.boxes.placed.boxes[slot]
}

fn used_layout(doc: &Document, node: NodeId) -> &Rc<Style> {
    &doc.kept.as_ref().expect("updated").used[&node].layout
}

#[test]
fn an_elements_box_holds_its_used_style_and_not_a_copy() {
    // Given, When: the used style is the one shared by every element
    // styled alike when the element has a style key (`restyle_share.rs`).
    // Elements made through `Dom` have none, so two of them hold two used
    // styles, and that two boxes share one is not asserted here.
    let (doc, divs) = elements("div", &[], 2);

    // Then
    for div in divs {
        assert!(
            Rc::ptr_eq(&box_of(&doc, div).style, used_layout(&doc, div)),
            "the box holds a copy of its used style"
        );
    }
}

#[test]
fn text_runs_hold_the_shared_run_style() {
    // Given
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    for text in ["a", "b"] {
        let div = doc.create_element("div");
        let run = doc.create_text(text);
        doc.append(div, run);
        doc.append(body, div);
    }

    // When
    doc.update(VIEWPORT).expect("updates");

    // Then
    let runs: Vec<&LayoutBox> = doc
        .boxes
        .placed
        .boxes
        .iter()
        .filter(|layout_box| matches!(layout_box.content, super::super::Content::Text(_)))
        .collect();
    assert_eq!(runs.len(), 2);
    for run in runs {
        assert!(
            Rc::ptr_eq(&run.style, &run_style()),
            "a run holds its own style"
        );
    }
}

#[test]
fn a_text_fields_box_changes_its_own_copy_and_not_its_used_style() {
    // Given, When
    let (doc, fields) = elements("input", &[("type", "text"), ("style", "width: 6em")], 1);

    // Then
    let field = box_of(&doc, fields[0]);
    let used = used_layout(&doc, fields[0]);
    assert_eq!(field.style.flex_direction, FlexDirection::Column);
    assert_eq!(field.style.display, Display::Flex);
    assert_ne!(
        used.flex_direction,
        FlexDirection::Column,
        "the field's centring reached its used style"
    );
}
