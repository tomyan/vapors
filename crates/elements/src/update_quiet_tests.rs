//! When an update has nothing to do (`update_quiet.rs`): each listed
//! input the update reads makes the next one not quiet, the inputs it
//! does not read leave it quiet, and a quiet update keeps the paint
//! (the debug check in `update` holds it to doing no work). Work owed
//! without a note: `update_quiet_owed_tests.rs`.

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::update::Viewport;

pub(super) const VIEWPORT: Viewport = Viewport {
    width: 400.0,
    height: 300.0,
    scale: 1.0,
};

/// A page of one styled row of text, updated once; the row.
pub(super) fn page() -> (Document, NodeId) {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_stylesheet("t.css", ".row { font-size: 10px; color: #123456; }")
        .expect("parses");
    let row = doc.create_element("div");
    doc.set_attribute(row, "class", "row");
    let text = doc.create_text("a row of text");
    doc.append(row, text);
    let body = doc.body();
    doc.append(body, row);
    doc.update(VIEWPORT).expect("updates");
    (doc, row)
}

/// A one-pixel image, as `register_image` takes it.
fn image() -> vapors_scene::RgbaImage {
    let size = vapors_scene::Size {
        width: 1,
        height: 1,
    };
    vapors_scene::RgbaImage {
        size,
        rgba: vec![255; 4],
    }
}

#[test]
fn an_update_with_nothing_changed_starts_quiet_keeps_the_paint_and_does_no_work() {
    // Given
    let (mut doc, _) = page();
    let revision = doc.painted().expect("painted").revision();

    // When
    let quiet = doc.quiet(VIEWPORT);
    doc.update(VIEWPORT).expect("updates");

    // Then
    assert_eq!(quiet, Some(revision));
    assert_eq!(doc.painted().expect("painted").revision(), revision);
}

#[test]
fn a_new_document_is_not_quiet() {
    // Given / When
    let doc = Document::new(FontSystem::bundle_only());

    // Then: nothing is painted, and every change is owed
    assert_eq!(doc.quiet(VIEWPORT), None);
}

#[test]
fn a_document_whose_last_update_was_refused_is_not_quiet() {
    // Given: an img naming no registered image, which the update refuses
    let (mut doc, row) = page();
    let img = doc.create_element("img");
    doc.set_attribute(img, "src", "missing.png");
    doc.append(row, img);
    assert!(doc.update(VIEWPORT).is_err(), "the update is refused");

    // When / Then: the refused update dropped the paint, and the change
    // it refused is still owed
    assert!(doc.painted().is_none(), "no paint after a refusal");
    assert_eq!(doc.quiet(VIEWPORT), None);
}

/// An input an update reads, named, and how to change it on the page.
pub(super) type Input = (&'static str, fn(&mut Document, NodeId));

/// Each input an update reads, made with nothing else changed.
fn inputs() -> Vec<Input> {
    vec![
        ("a text written", |doc, row| {
            let text = doc.children(row)[0];
            doc.set_text(text, "other text");
        }),
        ("an attribute set", |doc, row| {
            doc.set_attribute(row, "class", "other");
        }),
        ("a stylesheet added", |doc, _| {
            doc.add_stylesheet("u.css", ".row { color: red; }")
                .expect("parses");
        }),
        ("a node added", |doc, row| {
            let text = doc.create_text("more");
            doc.append(row, text);
        }),
        ("an image registered", |doc, _| {
            doc.register_image("a.png", image()).expect("registers");
        }),
        ("the thumbs' opacity changed", |doc, _| {
            doc.set_thumb_opacity(0.5);
        }),
    ]
}

#[test]
fn each_listed_input_the_update_reads_is_noted_and_makes_the_next_update_not_quiet() {
    for (input, change) in inputs() {
        // Given
        let (mut doc, row) = page();
        assert!(doc.quiet(VIEWPORT).is_some(), "{input}: quiet before");

        // When
        change(&mut doc, row);

        // Then: noted, as most inputs also leave work owed, which alone
        // would make the update not quiet
        assert!(doc.changed_since_update(), "{input}: noted");
        assert_eq!(doc.quiet(VIEWPORT), None, "{input}");
    }
}

#[test]
fn a_viewport_of_another_width_height_or_scale_is_not_quiet() {
    // Given
    let (doc, _) = page();
    let others = [
        Viewport {
            width: 401.0,
            ..VIEWPORT
        },
        Viewport {
            height: 301.0,
            ..VIEWPORT
        },
        Viewport {
            scale: 2.0,
            ..VIEWPORT
        },
    ];

    // When / Then
    for other in others {
        assert_eq!(doc.quiet(other), None, "{other:?}");
    }
}

#[test]
fn inputs_the_update_does_not_read_leave_it_quiet() {
    // Given
    let (mut doc, _) = page();
    let revision = doc.painted().expect("painted").revision();

    // When: the device's image side, which only later registrations
    // read, and the thumbs' opacity set to what it is
    doc.set_max_image_side(1);
    doc.set_thumb_opacity(1.0);

    // Then: quiet, and the update, held by the debug check to doing
    // nothing, keeps the paint
    assert_eq!(doc.quiet(VIEWPORT), Some(revision));
    doc.update(VIEWPORT).expect("updates");
    assert_eq!(doc.painted().expect("painted").revision(), revision);
}

#[test]
fn a_viewport_differing_only_in_the_sign_of_a_zero_is_not_quiet() {
    // Given: a page last updated 0 wide; the viewport is compared by
    // bits, as the box rebuild compares the scale (`same_viewport`)
    let (mut doc, _) = page();
    let zero = Viewport {
        width: 0.0,
        ..VIEWPORT
    };
    doc.update(zero).expect("updates");

    // When / Then
    assert!(doc.quiet(zero).is_some(), "quiet at the same viewport");
    let negative = Viewport {
        width: -0.0,
        ..VIEWPORT
    };
    assert_eq!(doc.quiet(negative), None);
}

#[test]
fn a_viewport_with_a_nan_is_never_quiet() {
    // Given: a page last updated at a NaN height, with nothing noted or
    // owed since. This pins `same_viewport`'s `==` half, which is there
    // because the paint compares the scale by `==` (`PaintedFrom::shows`)
    // and repaints at a NaN scale; a NaN scale cannot be set up here, as
    // text layout asserts on it in debug builds.
    let (mut doc, _) = page();
    let nan = Viewport {
        height: f32::NAN,
        ..VIEWPORT
    };
    doc.update(nan).expect("updates");
    assert!(
        !doc.changed_since_update() && !doc.owes_work(),
        "only the viewport can stop it"
    );

    // When / Then
    assert_eq!(doc.quiet(nan), None);
}
