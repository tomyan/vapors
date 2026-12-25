//! Defects an independent review of 1593b485 found by reading
//! (`~/.cache/e559-arch/REVIEW-independent-1593b485.md`), each held by a
//! test that failed before its fix.

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use super::selection_tests::hinted;
use crate::document::Document;
use crate::layout::lane_page::element;
use crate::layout::region::build::production_selection;
use crate::layout::region::parity::assert_as_off;
use crate::update::Viewport;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "B1: a record the nested tree writes clears the kept shape's `recorded` (layout/region_nested.rs \
    lay_out); B2: the build guard refuses a rounded root (layout/region_style.rs root_part); members of a root left \
    unpainted: painted_members.rs member_visible, paint_skip_reach.rs paints_within; reproduce: \
    cargo nextest run -p vapors-elements layout::region::review_tests";

/// A flex row as wide as its container (`.chip`), one with rounded
/// corners (`.round`), and the list of `far_rows`.
const CSS: &str = "body { margin: 0 } .chip { display: flex; gap: 4px } .round { border-radius: 6px } \
    .list { width: 200px; height: 100px; overflow: auto } \
    .card { overflow: hidden; border-radius: 12px; background-color: #fff } \
    .far { position: relative; height: 40px; background-color: #eee; font-size: 10px } \
    .big { font-size: 30px } .unseen { visibility: hidden }";

/// A page of one hinted root for each of `roots` (its class and its
/// items' texts), regions off and on.
fn pages(roots: &[(&str, &[&str])]) -> [(Document, Vec<NodeId>); 2] {
    [true, false].map(|regions_off| {
        let mut doc = Document::new(FontSystem::bundle_only());
        doc.boxes.regions_off = regions_off;
        let nodes = roots
            .iter()
            .map(|(class, texts)| hinted(&mut doc, class, "label", texts));
        let nodes = nodes.collect();
        doc.add_stylesheet("page.css", CSS).expect("parses");
        (doc, nodes)
    })
}

fn updated(pages: &mut [(Document, Vec<NodeId>); 2], width: f32) {
    let viewport = Viewport {
        width,
        height: 400.0,
        scale: 1.0,
    };
    for (doc, _) in pages {
        doc.update(viewport).expect("updates");
    }
}

#[test]
fn a_row_the_nested_tree_laid_out_narrow_is_recorded_again_at_its_earlier_width() {
    // Given: a row whose two items fit at 600 px, laid out by the program
    let _production = production_selection();
    let mut pages = pages(&[("chip", &["Order number", "Total amount"])]);
    updated(&mut pages, 600.0);
    assert_as_off(&pages[0].0, &pages[1].0, FIX);

    // When: narrower than its items, where the nested tree lays it out
    // and writes its record; then 600 px again
    updated(&mut pages, 60.0);
    let narrow = pages[1].0.boxes.region_counts;
    assert_as_off(&pages[0].0, &pages[1].0, FIX);
    updated(&mut pages, 600.0);

    // Then: the members are where the 600 px layout puts them
    assert!(
        narrow.left_ask > 0,
        "the narrow ask stayed in the program: {narrow:?}; {FIX}"
    );
    assert_as_off(&pages[0].0, &pages[1].0, FIX);
}

#[test]
fn a_root_with_rounded_corners_does_not_stand_and_hits_as_with_regions_off() {
    // Given / When: a rounded flex row of two items
    let _production = production_selection();
    let mut pages = pages(&[("chip round", &["one", "two"])]);
    updated(&mut pages, 600.0);

    // Then: its own part shapes its hit alone, so it keeps its boxes; a
    // point over an item hits as with regions off
    let [(off, _), (on, _)] = &pages;
    assert_eq!(on.boxes.regions.records().count(), 0, "{FIX}");
    assert_as_off(off, on, FIX);
}

/// A list 100 px high of 200 rows, each holding a hinted row of one
/// label, updated; then a row put in after every fourth and updated
/// again: the new rows far from the view are left unpainted
/// (`paint_skip.rs`; their 10 px text reaches less than half the view). The page and the hinted roots of the new rows.
pub(super) fn far_rows(regions_off: bool) -> (Document, Vec<NodeId>) {
    far_rows_of(regions_off, "far")
}

/// As `far_rows`, the new rows of `class`.
fn far_rows_of(regions_off: bool, class: &str) -> (Document, Vec<NodeId>) {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.boxes.regions_off = regions_off;
    doc.add_stylesheet("page.css", CSS).expect("parses");
    let body = doc.body();
    let list = element(&mut doc, body, "list", None);
    let card = element(&mut doc, list, "card", None);
    let kept: Vec<NodeId> = (0..200)
        .map(|_| element(&mut doc, card, "far", None))
        .collect();
    for &row in &kept {
        hinted_in(&mut doc, row, "kept");
    }
    doc.update(FAR_VIEW).expect("updates");
    let mut roots = Vec::new();
    for before in kept.iter().skip(1).step_by(4) {
        let row = doc.create_element("div");
        doc.set_attribute(row, "class", class);
        doc.insert_before(card, row, Some(*before));
        roots.push(hinted_in(&mut doc, row, "shown"));
    }
    doc.update(FAR_VIEW).expect("updates");
    (doc, roots)
}

/// A hinted `.chip` under `row` holding a label of `text`.
fn hinted_in(doc: &mut Document, row: NodeId, text: &str) -> NodeId {
    let root = element(doc, row, "chip", None);
    doc.arena
        .get_mut(root, "hint")
        .element_mut()
        .expect("an element")
        .region_hint = true;
    element(doc, root, "label", Some(text));
    root
}

pub(super) const FAR_VIEW: Viewport = Viewport {
    width: 200.0,
    height: 200.0,
    scale: 1.0,
};

#[test]
fn a_member_of_a_row_left_unpainted_is_visible_as_with_regions_off() {
    // Given / When
    let _production = production_selection();
    let ((off, _), (on, roots)) = (far_rows(true), far_rows(false));

    // Then: the last new row is left unpainted on both pages, stands as
    // a region, and its label is visible on both
    let root = *roots.last().expect("rows shown");
    assert_eq!(
        (unpainted(&off, root), unpainted(&on, root)),
        (true, true),
        "{FIX}"
    );
    assert!(on.boxes.regions.record(root).is_some(), "{FIX}");
    let label = on.children(root)[0];
    let visible = |doc: &Document| doc.painted().expect("painted").is_visible(label);
    assert_eq!((visible(&off), visible(&on)), (true, true), "{FIX}");
}

/// Whether `root`'s box was left unpainted by `doc`'s last paint.
fn unpainted(doc: &Document, root: NodeId) -> bool {
    let slot = doc.boxes.placed.slots.of(crate::layout::Key::Element(root));
    let painted = doc.painted().expect("painted");
    painted.unpainted.holds(slot.expect("a box"))
}

#[test]
fn a_member_of_an_unpainted_row_removed_is_no_longer_visible() {
    // Given: the last new row, left unpainted, its label visible
    let _production = production_selection();
    let ((mut off, off_roots), (mut on, on_roots)) = (far_rows(true), far_rows(false));
    let labels = [&off, &on].map(|doc| doc.children(*on_roots.last().expect("rows"))[0]);
    assert_eq!(off_roots, on_roots, "the pages are built alike; {FIX}");

    // When: its row is removed
    for doc in [&mut off, &mut on] {
        let root = *on_roots.last().expect("rows");
        let row = doc.parent(root).expect("a row");
        doc.remove(row);
        doc.update(FAR_VIEW).expect("updates");
    }

    // Then
    let visible = |doc: &Document, label| doc.painted().expect("painted").is_visible(label);
    assert_eq!(
        (visible(&off, labels[0]), visible(&on, labels[1])),
        (false, false),
        "{FIX}"
    );
}

#[test]
fn a_far_root_whose_run_reaches_past_half_the_view_is_painted() {
    // Given / When: rows of 30 px text, whose glyphs may reach 120 px,
    // past the 50 px a box left unpainted may reach (`paint_skip.rs`)
    let _production = production_selection();
    let (on, roots) = far_rows_of(false, "far big");

    // Then: the root stands and its part, which paints the run, is painted
    let root = *roots.last().expect("rows shown");
    assert!(on.boxes.regions.record(root).is_some(), "{FIX}");
    assert!(!unpainted(&on, root), "{FIX}");
}

#[test]
fn a_hidden_member_of_an_unpainted_row_is_not_visible() {
    // Given: the last new row, left unpainted
    let _production = production_selection();
    let ((mut off, _), (mut on, roots)) = (far_rows(true), far_rows(false));
    let root = *roots.last().expect("rows shown");
    let label = on.children(root)[0];

    // When: its label is hidden
    for doc in [&mut off, &mut on] {
        doc.set_attribute(label, "class", "label unseen");
        doc.update(FAR_VIEW).expect("updates");
    }

    // Then: the row is still unpainted, the root stands, and the label
    // is not visible on either page
    assert_eq!(
        (unpainted(&off, root), unpainted(&on, root)),
        (true, true),
        "{FIX}"
    );
    assert!(on.boxes.regions.record(root).is_some(), "{FIX}");
    let visible = |doc: &Document| doc.painted().expect("painted").is_visible(label);
    assert_eq!((visible(&off), visible(&on)), (false, false), "{FIX}");
}
