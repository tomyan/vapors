use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use super::PaintExtras;
use crate::document::Document;
use crate::update::Viewport;

const VIEWPORT: Viewport = Viewport {
    width: 200.0,
    height: 100.0,
    scale: 1.0,
};

const RANGE: crate::range::Range = crate::range::Range {
    min: 0.0,
    max: 1.0,
    step: None,
    base: 0.0,
    value: 0.0,
};

/// Some node, for a record that names one.
fn any_node() -> NodeId {
    Document::new(FontSystem::bundle_only()).body()
}

#[test]
fn a_record_with_nothing_set_is_not_kept() {
    // Given
    let extras = PaintExtras::default();

    // When
    let kept = extras.boxed();

    // Then
    assert!(kept.is_none());
}

/// Sets one field of a record.
type SetField = fn(&mut PaintExtras);

#[test]
fn a_record_with_any_one_field_set_is_kept() {
    // Given: each field set alone; all but `icon`, as a `vapors_text::Icon`
    // is made only from parsed paths
    let cases: [(&str, SetField); 10] = [
        ("surface", |e| e.surface = Some("gpu".into())),
        ("range", |e| e.range = Some(RANGE)),
        ("checked", |e| e.checked = Some(false)),
        ("switch", |e| e.switch = true),
        ("text_field", |e| e.text_field = true),
        ("placeholder", |e| e.placeholder = Some(String::new())),
        ("run_of_field", |e| e.run_of_field = Some(any_node())),
        ("text_marks", |e| {
            e.text_marks = Some(crate::text_marks::TextMarks::default());
        }),
        ("svg_shapes", |e| {
            e.svg_shapes = Some(std::rc::Rc::new(crate::svg_shapes::SvgShapes {
                view_box: [0.0; 4],
                parts: Vec::new(),
            }));
        }),
        ("image", |e| {
            e.image = Some(std::rc::Rc::new(vapors_scene::RgbaImage {
                size: vapors_scene::Size {
                    width: 0,
                    height: 0,
                },
                rgba: Vec::new(),
            }));
        }),
    ];
    for (field, set) in cases {
        let mut extras = PaintExtras::default();
        set(&mut extras);

        // When
        let kept = extras.boxed();

        // Then
        assert!(kept.is_some(), "a record with only {field} set is dropped");
    }
}

/// `tag` with `attributes` and the `text` given, in a flex row under
/// body (a checkbox is laid out only as a flex item), updated once; the
/// document and the element.
fn one_element(tag: &str, attributes: &[(&str, &str)], text: Option<&str>) -> (Document, NodeId) {
    let mut doc = Document::new(FontSystem::bundle_only());
    let row = doc.create_element("div");
    doc.set_attribute(row, "style", "display: flex");
    let body = doc.body();
    doc.append(body, row);
    let node = doc.create_element(tag);
    for (name, value) in attributes {
        doc.set_attribute(node, name, value);
    }
    if let Some(text) = text {
        let run = doc.create_text(text);
        doc.append(node, run);
    }
    doc.append(row, node);
    doc.update(VIEWPORT).expect("updates");
    (doc, node)
}

#[test]
fn a_plain_element_and_its_text_hold_no_record() {
    // Given, When
    let (doc, div) = one_element("div", &[], Some("a"));

    // Then
    let slot = doc.boxes.slot_of(div).expect("the div has a box");
    let layout_box = &doc.boxes.placed.boxes[slot];
    assert!(layout_box.extras.is_none(), "the div holds a record");
    let run = layout_box.children[0];
    assert!(
        doc.boxes.placed.boxes[run].extras.is_none(),
        "its text holds a record"
    );
}

#[test]
fn a_checkbox_holds_a_record_saying_it_is_unchecked() {
    // Given, When
    let (doc, input) = one_element("input", &[("type", "checkbox")], None);

    // Then
    let slot = doc.boxes.slot_of(input).expect("the checkbox has a box");
    assert_eq!(doc.boxes.placed.boxes[slot].checked(), Some(false));
}
