//! A lane row is not redone when only its container's clip rectangle
//! changed (`kept_clips.rs` `visit`): its clip is none and its frame is
//! itself, so it reads its container only through the box that rounds it.
//! The debug build also compares every update's clips with a fresh
//! paint's (`kept_paint_check.rs`), so a skip that is wrong panics there.

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::update::Viewport;

const VIEWPORT: Viewport = Viewport {
    width: 200.0,
    height: 200.0,
    scale: 1.0,
};
const ROWS: usize = 60;

const CSS: &str = "body { margin: 0; } \
    .list { width: 200px; height: 100px; overflow: auto; } \
    .card { position: relative; overflow: hidden; background-color: #fff; } \
    .round { border-radius: 12px; } \
    .big { border-radius: 40px; } \
    .row { height: 40px; box-sizing: border-box; background-color: #eee; }";

struct Page {
    doc: Document,
    card: NodeId,
    rows: Vec<NodeId>,
}

/// A scrolling list holding a clipping card of `ROWS` rows of 40 px: a
/// framed lane, unless `out_of_flow` puts an absolute child in the card,
/// which the layout does not frame a lane around.
fn page(out_of_flow: bool, rounded: bool) -> Page {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_stylesheet("t.css", CSS).expect("parses");
    let body = doc.body();
    let list = element(&mut doc, body, "list");
    let card = element(&mut doc, list, if rounded { "card round" } else { "card" });
    let rows: Vec<NodeId> = (0..ROWS).map(|_| element(&mut doc, card, "row")).collect();
    if out_of_flow {
        let child = element(&mut doc, card, "");
        doc.set_attribute(child, "style", "position: absolute");
    }
    doc.update(VIEWPORT).expect("updates");
    Page { doc, card, rows }
}

fn element(doc: &mut Document, parent: NodeId, class: &str) -> NodeId {
    let node = doc.create_element("div");
    doc.set_attribute(node, "class", class);
    doc.append(parent, node);
    node
}

/// Removes rows `from..` and updates: the card gets shorter.
fn shorten(page: &mut Page, from: usize) -> crate::UpdateCounts {
    for node in page.rows[from..].iter().copied() {
        page.doc.remove(node);
    }
    page.doc.update(VIEWPORT).expect("updates");
    page.doc.update_counts()
}

#[test]
fn lane_rows_are_not_redone_when_their_card_gets_shorter() {
    // Given
    let mut page = page(false, false);

    // When: 20 of the 60 rows go, so the card's clip rectangle changes
    let counts = shorten(&mut page, 40);

    // Then: the 40 rows that stay are not visited, not only not painted
    assert!(
        counts.clips_redone <= 5,
        "{} clips redone",
        counts.clips_redone
    );
    assert_eq!(counts.parts_visited_kept, 0);
}

#[test]
fn rows_that_are_not_a_lane_are_all_redone_when_their_card_gets_shorter() {
    // Given: a card with an out-of-flow child, so its rows are not a lane
    let mut page = page(true, false);

    // When
    let counts = shorten(&mut page, 40);

    // Then: each takes its clip from the card, whose clip changed
    assert!(
        counts.clips_redone >= 40,
        "{} clips redone",
        counts.clips_redone
    );
}

#[test]
fn lane_rows_are_redone_when_their_card_starts_rounding() {
    // Given
    let mut page = page(false, false);

    // When: the card's clip becomes a rounded one, which the rows' frames read
    let card = page.card;
    page.doc.set_attribute(card, "class", "card round");
    page.doc.update(VIEWPORT).expect("updates");
    let counts = page.doc.update_counts();

    // Then
    assert!(
        counts.clips_redone >= ROWS,
        "{} clips redone",
        counts.clips_redone
    );
}

#[test]
fn lane_rows_are_redone_when_their_card_stops_rounding() {
    // Given
    let mut page = page(false, true);
    let card = page.card;

    // When
    page.doc.set_attribute(card, "class", "card");
    page.doc.update(VIEWPORT).expect("updates");

    // Then
    assert!(page.doc.update_counts().clips_redone >= ROWS);
}

#[test]
fn a_card_that_gets_shorter_while_rounded_keeps_rows_redone_by_its_rounding_alone() {
    // Given: a rounded card, so each row's frame is rounded by it
    let mut page = page(false, true);

    // When: every third row goes, so it gets shorter, its rounding box unchanged
    for node in page.rows.iter().step_by(3).copied().collect::<Vec<_>>() {
        page.doc.remove(node);
    }
    page.doc.update(VIEWPORT).expect("updates");
    let counts = page.doc.update_counts();

    // Then: the rows' frames still round by the same box, so none is visited
    assert!(
        counts.clips_redone <= 5,
        "{} clips redone",
        counts.clips_redone
    );
}

#[test]
fn rows_that_become_a_lane_while_their_card_gets_shorter_are_redone() {
    // Given: a card with an out-of-flow child, so its rows are not a lane
    let mut page = page(true, false);

    // When: the child goes and rows go with it, in one update
    let child = page
        .doc
        .children(page.card)
        .last()
        .copied()
        .expect("the child");
    page.doc.remove(child);
    let counts = shorten(&mut page, 40);

    // Then: the rows are framed now, so each is redone for its new frame
    assert!(
        counts.clips_redone >= 40,
        "{} clips redone",
        counts.clips_redone
    );
}

#[test]
fn lane_rows_are_redone_when_their_card_grows_until_its_corners_fit() {
    // Given: a card whose corners (40 px radii) do not fit its 50 px height
    let mut page = page(false, false);
    let card = page.card;
    page.doc.set_attribute(card, "class", "card big");
    page.doc.set_attribute(card, "style", "height: 50px");
    page.doc.update(VIEWPORT).expect("updates");

    // When: it grows to hold them, which changes its rounding and moves no row
    page.doc.set_attribute(card, "style", "height: 300px");
    page.doc.update(VIEWPORT).expect("updates");
    let counts = page.doc.update_counts();

    // Then: each row is redone for the rounding of its frame
    assert!(
        counts.clips_redone >= ROWS,
        "{} clips redone",
        counts.clips_redone
    );
}

#[test]
fn rows_that_stop_being_a_lane_while_their_card_gets_shorter_are_redone() {
    // Given: a card whose rows are a lane, each its own frame
    let mut page = page(false, false);

    // When: an out-of-flow child comes and rows go, in one update, so the rows
    // are not framed any more and the card's clip changes
    let child = element(&mut page.doc, page.card, "");
    page.doc.set_attribute(
        child,
        "style",
        "position: absolute; width: 1px; height: 1px",
    );
    let counts = shorten(&mut page, 40);

    // Then: each row's frame is the card's again, so each is redone
    assert!(
        counts.clips_redone >= 40,
        "{} clips redone",
        counts.clips_redone
    );
}
