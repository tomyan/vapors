//! When an update has nothing to do (`update_quiet.rs`): every input the
//! update reads makes the next one not quiet, the inputs it does not
//! read leave it quiet, and a quiet update keeps the paint and does no
//! work. A debug build's check of that fails on a change made without a
//! note.

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use super::as_quiet;
use crate::document::Document;
use crate::update::Viewport;

const VIEWPORT: Viewport = Viewport {
    width: 400.0,
    height: 300.0,
    scale: 1.0,
};

/// A page of one styled row of text, updated once; the row.
fn page() -> (Document, NodeId) {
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
    let counts = doc.update_counts();
    assert_eq!(counts, as_quiet(&counts));
}

#[test]
fn a_new_document_is_not_quiet() {
    // Given / When
    let doc = Document::new(FontSystem::bundle_only());

    // Then: nothing has been painted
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

    // When / Then: the refused update dropped the paint
    assert_eq!(doc.quiet(VIEWPORT), None);
}

/// An input an update reads, named, and how to change it on the page.
type Input = (&'static str, fn(&mut Document, NodeId));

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
fn every_input_the_update_reads_makes_the_next_update_not_quiet() {
    for (input, change) in inputs() {
        // Given
        let (mut doc, row) = page();
        assert!(doc.quiet(VIEWPORT).is_some(), "{input}: quiet before");

        // When
        change(&mut doc, row);

        // Then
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

    // Then
    assert_eq!(doc.quiet(VIEWPORT), Some(revision));
    doc.update(VIEWPORT).expect("updates");
    let big = vapors_scene::RgbaImage {
        size: vapors_scene::Size {
            width: 2,
            height: 1,
        },
        rgba: vec![255; 8],
    };
    doc.register_image("big.png", big)
        .expect_err("over the side set before the update");
}

#[test]
fn work_owed_with_nothing_noted_makes_the_next_update_not_quiet() {
    let owed: [Input; 3] = [
        ("every box marked", |doc, _| {
            doc.boxes.marks.all = true;
        }),
        ("a new event declared", |doc, _| {
            doc.declare_events(&["e684"]);
        }),
        ("a node to check again", |doc, row| {
            doc.checks.marked.insert(row);
        }),
    ];
    for (input, owe) in owed {
        // Given
        let (mut doc, row) = page();

        // When
        owe(&mut doc, row);

        // Then
        assert!(!doc.changed_since_update(), "{input}: nothing noted");
        assert_eq!(doc.quiet(VIEWPORT), None, "{input}");
    }
}

#[test]
fn a_page_showing_nothing_is_never_quiet() {
    // Given: html hidden, so no box is kept and every update builds
    // and paints afresh
    let (mut doc, _) = page();
    doc.add_stylesheet("h.css", "html { display: none; }")
        .expect("parses");
    doc.update(VIEWPORT).expect("updates");

    // When / Then
    assert!(!doc.changed_since_update());
    assert_eq!(doc.quiet(VIEWPORT), None);
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "an update with nothing noted since the last did work")]
fn a_debug_build_catches_a_change_made_without_a_note() {
    // Given: the thumbs' opacity, which paint reads, changed with no
    // note, as a setter that forgot `note_change` would
    let (mut doc, _) = page();
    doc.thumb_alpha = 0;

    // When / Then: the update paints again
    let _ = doc.update(VIEWPORT);
}
