//! Chromium's boxes for a fixture and vapors-elements' for the same
//! page, and where they differ: what `corpus.rs` compares for a
//! document first shown at each viewport, and `corpus_resized.rs` for
//! one document taken through them.

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::Value;
use vapors_elements::{BoxRect, Document, Viewport};
use vapors_elements_corpus::Fixture;
use vapors_elements_corpus::oracle::fixtures_dir;
use vapors_elements_corpus::page::NOT_BOXES;
use vapors_text::FontSystem;

use super::{images, scroll};

/// Chromium lays out in 1/64 px units.
const LAYOUT_UNIT: f64 = 1.0 / 64.0;

/// Chromium's boxes for each viewport of fixture `name`.
#[allow(clippy::cast_possible_truncation)] // viewports are a few hundred pixels
pub fn chromium_boxes(name: &str) -> Vec<(Viewport, Vec<(String, BoxRect)>)> {
    let path = fixtures_dir().join(format!("{name}.boxes.json"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "{}: {e}; run cargo run -p vapors-elements-corpus --example layout_oracle",
            path.display()
        )
    });
    let json: Value =
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let sections = json["viewports"]
        .as_array()
        .unwrap_or_else(|| panic!("{}: no viewports", path.display()));
    assert!(
        !sections.is_empty(),
        "{}: an empty viewport list compares nothing; run cargo run -p vapors-elements-corpus --example layout_oracle",
        path.display()
    );
    sections
        .iter()
        .map(|section| {
            let size = |i: usize| section["viewport"][i].as_f64().expect("viewport") as f32;
            let scale = section["scale"].as_f64().unwrap_or_else(|| {
                panic!(
                    "{}: a viewport with no scale; run cargo run -p vapors-elements-corpus --example layout_oracle",
                    path.display()
                )
            }) as f32;
            let viewport = Viewport {
                width: size(0),
                height: size(1),
                scale,
            };
            let boxes = section["boxes"]
                .as_array()
                .expect("boxes")
                .iter()
                .map(read_box)
                .collect();
            (viewport, boxes)
        })
        .collect()
}

#[allow(clippy::cast_possible_truncation)]
fn read_box(row: &Value) -> (String, BoxRect) {
    let get = |key: &str| {
        row[key]
            .as_f64()
            .unwrap_or_else(|| panic!("box {row} has no {key}")) as f32
    };
    let rect = BoxRect {
        x: get("x"),
        y: get("y"),
        width: get("width"),
        height: get("height"),
    };
    (row["tag"].as_str().expect("tag").to_owned(), rect)
}

/// The fixture mounted in a document of its own, not yet updated.
pub fn mounted(fixture: &Fixture) -> Rc<RefCell<Document>> {
    let doc = Rc::new(RefCell::new(Document::new(FontSystem::bundle_only())));
    // the mount registers the fixture's sheet itself
    let body = doc.borrow().body();
    (fixture.mount)(&doc, body);
    images::register_fixture_images(&mut doc.borrow_mut());
    doc
}

/// `doc` updated at `viewport`, scrolled as the fixture says: every
/// element's border box, as the oracle page lists them.
pub fn boxes_at(
    doc: &Rc<RefCell<Document>>,
    name: &str,
    viewport: Viewport,
) -> Vec<(String, BoxRect)> {
    let mut doc = doc.borrow_mut();
    if let Err(errors) = doc.update(viewport) {
        panic!("{name}: the update was refused: {errors:#?}");
    }
    if scroll::as_the_fixture_says(&mut doc, name) {
        doc.update(viewport).expect("updates again");
    }
    let painted = doc.painted().expect("painted");
    doc.elements()
        .into_iter()
        .filter(|node| !doc.tag(*node).is_some_and(|tag| NOT_BOXES.contains(&tag)))
        .map(|node| {
            let tag = doc.tag(node).expect("an element").to_owned();
            // An element with no box (display: none, or inside one) is
            // all zeros, as getBoundingClientRect gives it.
            let rect = painted.border_box(node).unwrap_or(BoxRect {
                x: 0.0,
                y: 0.0,
                width: 0.0,
                height: 0.0,
            });
            (tag, rect)
        })
        .collect()
}

/// `WxH@S`, as a fixture's viewport comment writes it.
pub fn size(viewport: Viewport) -> String {
    format!("{}x{}@{}", viewport.width, viewport.height, viewport.scale)
}

pub fn tolerance(style: &str) -> f64 {
    style
        .split("/* tolerance ")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .map_or(LAYOUT_UNIT, |n| {
            n.parse().expect("a number after `/* tolerance`")
        })
}

pub fn differences(
    ours: &[(String, BoxRect)],
    theirs: &[(String, BoxRect)],
    tolerance: f64,
) -> Vec<String> {
    let mut out = Vec::new();
    for (index, ((tag, a), (their_tag, b))) in ours.iter().zip(theirs).enumerate() {
        let edges = [
            (a.x, b.x),
            (a.y, b.y),
            (a.width, b.width),
            (a.height, b.height),
        ];
        if tag != their_tag
            || edges
                .iter()
                .any(|(p, q)| f64::from(p - q).abs() > tolerance)
        {
            out.push(format!(
                "element {index}: ours <{tag}> {a:?}, Chromium's <{their_tag}> {b:?}"
            ));
        }
    }
    if ours.len() != theirs.len() {
        out.push(format!(
            "{} elements here, {} in Chromium's boxes",
            ours.len(),
            theirs.len()
        ));
    }
    out
}
