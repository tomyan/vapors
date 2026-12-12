//! A box that cannot clip, is not a scroll container and sits under no rounded clip is given its
//! clips without the full computation (`kept_clips.rs` `redo`, `ClipInputs::plain`). The debug build
//! holds every update's clips to a fresh paint's (`kept_paint_check.rs`), so a box wrongly taken for
//! plain panics there; these tests also count the full computations, so a box that is plain is
//! seen to skip it and one that is not is seen to take it.

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::kept_order::FULL_CLIPS;
use crate::update::Viewport;

const VIEWPORT: Viewport = Viewport {
    width: 200.0,
    height: 200.0,
    scale: 1.0,
};
const CSS: &str = "body { margin: 0; } .list { width: 200px; height: 100px; overflow: auto; } \
    .row { height: 40px; background-color: #eee; } \
    .cut { overflow: hidden; height: 20px; } \
    .round { overflow: hidden; border-radius: 8px; height: 20px; } \
    .scroll { overflow: auto; height: 20px; } \
    .card { overflow: hidden; border-radius: 12px; } \
    .abs { position: absolute; width: 5px; height: 5px; } \
    input { display: block; width: 6em; }";

fn page() -> (Document, NodeId) {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_stylesheet("t.css", CSS).expect("parses");
    let body = doc.body();
    let list = doc.create_element("div");
    doc.set_attribute(list, "class", "list");
    doc.append(body, list);
    for _ in 0..10 {
        row(&mut doc, list, "");
    }
    doc.update(VIEWPORT).expect("updates");
    (doc, list)
}

/// A row under `list` holding, when `child` is not empty, a child of that class and a text.
fn row(doc: &mut Document, list: NodeId, child: &str) {
    let row = doc.create_element("div");
    doc.set_attribute(row, "class", "row");
    let inner = doc.create_element(if child == "field" { "input" } else { "div" });
    if child != "field" {
        doc.set_attribute(inner, "class", child);
    }
    let text = doc.create_text("a row");
    doc.append(inner, text);
    doc.append(row, inner);
    doc.append(list, row);
}

/// The full clip computations of the update that adds 20 rows of `child`.
fn full_computations(child: &str) -> usize {
    let (mut doc, list) = page();
    for _ in 0..20 {
        row(&mut doc, list, child);
    }
    FULL_CLIPS.with(|calls| calls.set(0));
    doc.update(VIEWPORT).expect("updates");
    FULL_CLIPS.with(std::cell::Cell::get)
}

#[test]
fn rows_of_plain_boxes_are_given_their_clips_without_the_full_computation() {
    // Given, When: 20 rows of 3 plain boxes each are added (60 boxes)
    let full = full_computations("");

    // Then
    assert!(full < 10, "{full} full computations for 60 plain boxes");
}

#[test]
fn a_box_that_clips_takes_the_full_computation() {
    assert!(full_computations("cut") >= 20);
}

#[test]
fn a_box_that_clips_and_rounds_takes_the_full_computation() {
    assert!(full_computations("round") >= 20);
}

#[test]
fn a_scroll_container_takes_the_full_computation() {
    assert!(full_computations("scroll") >= 20);
}

#[test]
fn a_text_field_takes_the_full_computation() {
    assert!(full_computations("field") >= 20);
}

#[test]
fn an_out_of_flow_box_is_given_the_clips_of_its_place() {
    // an absolute child is plain (it clips nothing) but is not in flow: the update must still agree
    // with a fresh paint, which the debug build checks
    assert!(full_computations("abs") < 20);
}

#[test]
fn a_box_that_stops_clipping_loses_its_rounding_entry() {
    // Given: a box that rounds its content, so the clips keep its rounding box for hit testing
    let (mut doc, list) = page();
    let rounded = doc.create_element("div");
    doc.set_attribute(rounded, "class", "round");
    let text = doc.create_text("a rounded box");
    doc.append(rounded, text);
    doc.append(list, rounded);
    doc.update(VIEWPORT).expect("updates");

    // When: it stops clipping and rounding, in one update, so it is plain and redone
    doc.set_attribute(rounded, "class", "");
    doc.update(VIEWPORT).expect("updates");

    // Then: the debug build held the clips' rounding entries to a fresh paint's, which has none
    assert!(doc.painted().is_some());
}

/// The full clip computations of the update that adds 20 rows of `child` to a rounded card, whose
/// rows are a lane: every box in a row is in a rounded frame.
fn full_computations_in_a_rounded_card(child: &str) -> usize {
    let (mut doc, list) = page();
    let card = doc.create_element("div");
    doc.set_attribute(card, "class", "card");
    doc.append(list, card);
    for _ in 0..60 {
        row(&mut doc, card, "");
    }
    doc.update(VIEWPORT).expect("updates");
    for _ in 0..20 {
        row(&mut doc, card, child);
    }
    FULL_CLIPS.with(|calls| calls.set(0));
    doc.update(VIEWPORT).expect("updates");
    FULL_CLIPS.with(std::cell::Cell::get)
}

#[test]
fn plain_boxes_in_a_rounded_lane_frame_are_given_their_clips_without_the_full_computation() {
    // Given, When: 20 rows of 3 plain boxes each are added to a rounded card
    let full = full_computations_in_a_rounded_card("");

    // Then: only the boxes that are frames of their own (the rows) take it
    assert!(full < 40, "{full} full computations for 60 plain boxes");
}

#[test]
fn a_box_that_clips_in_a_rounded_lane_frame_takes_the_full_computation() {
    assert!(full_computations_in_a_rounded_card("round") >= 20);
}
