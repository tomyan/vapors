//! Regions on, edits (E559 P2 slice 7): after each kind of edit to a
//! region's members the page is as with regions off (`region_parity.rs`):
//! a member's text, a paint-only style, its height, a member inserted and
//! one removed. A member edit lays its root out again, so the record is
//! rebuilt, and the region stands throughout.

use vapors_dom::{Dom, NodeId as DomNode};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::layout::lane_page::{VIEWPORT, element};
use crate::layout::region::parity::assert_as_off;

/// Where a failure here points, and how to rerun it.
pub(super) const FIX: &str = "a member edit must reach its region root (layout/owners.rs resolves to the nearest box) and \
    repaint its part; reproduce: cargo nextest run -p vapors-elements layout::region::edits";

pub(super) const CSS: &str = "body { margin: 0 } .card { width: 200px; padding: 3px } \
    .text { padding: 2px 4px } .line { margin: 1px 6px; padding: 1px 2px; border-top: 1px solid #333; color: #123 } \
    .blue { color: #00f; background-color: #eef } .tall { height: 24px } .round { border-radius: 3px; border: 1px solid #333 }";

/// `div.card > div.text > (div.line "one" > div.line "inner", div.line
/// "two", div.line "three")`, regions `with_regions`, lanes `lanes`, the text block
/// hinted: the document, the text block and the lines in tree order.
pub(super) fn page(with_regions: bool, lanes: bool) -> (Document, DomNode, Vec<DomNode>) {
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let card = element(&mut doc, body, "card", None);
    let text = element(&mut doc, card, "text", None);
    doc.arena
        .get_mut(text, "hint")
        .element_mut()
        .expect("an element")
        .region_hint = true;
    let one = element(&mut doc, text, "line", Some("one"));
    let inner = element(&mut doc, one, "line", Some("inner"));
    let rest = ["two", "three"].map(|words| element(&mut doc, text, "line", Some(words)));
    doc.add_stylesheet("page.css", CSS).expect("parses");
    doc.boxes.regions_off = !with_regions;
    doc.boxes.lanes_off = !lanes;
    doc.update(VIEWPORT).expect("updates");
    (doc, text, [vec![one, inner], rest.to_vec()].concat())
}

/// An edit given the document, the text block and the lines.
pub(super) type Edit = fn(&mut Document, DomNode, &[DomNode]);

/// Both pages, regions off then on, after `edits` in turn, each updated.
pub(super) fn edited(by_lane: bool, edits: &[Edit]) -> [(Document, DomNode); 2] {
    [false, true].map(|with_regions| {
        let (mut doc, text, lines) = page(with_regions, by_lane);
        for edit in edits {
            edit(&mut doc, text, &lines);
            doc.update(VIEWPORT).expect("updates");
        }
        (doc, text)
    })
}

pub(super) fn retext(doc: &mut Document, _: DomNode, lines: &[DomNode]) {
    let words = doc.children(lines[2])[0];
    doc.set_text(words, "two, longer now");
}

pub(super) fn recolour(doc: &mut Document, _: DomNode, lines: &[DomNode]) {
    doc.set_attribute(lines[1], "class", "line blue");
}

pub(super) fn heighten(doc: &mut Document, _: DomNode, lines: &[DomNode]) {
    doc.set_attribute(lines[0], "class", "line tall");
}

pub(super) fn insert(doc: &mut Document, text: DomNode, lines: &[DomNode]) {
    let added = doc.create_element("div");
    doc.set_attribute(added, "class", "line");
    let words = doc.create_text("added");
    doc.append(added, words);
    doc.insert_before(text, added, Some(lines[3]));
}

pub(super) fn remove(doc: &mut Document, _: DomNode, lines: &[DomNode]) {
    doc.remove(lines[2]);
}

#[test]
fn each_member_edit_leaves_the_page_as_with_regions_off() {
    let edits: [(&str, Edit); 5] = [
        ("text", retext),
        ("colour", recolour),
        ("height", heighten),
        ("insert", insert),
        ("remove", remove),
    ];
    for lanes in [false, true] {
        for (name, edit) in edits {
            // Given / When
            let [(off, _), (on, text)] = edited(lanes, &[edit]);

            // Then
            assert!(
                on.boxes.regions.record(text).is_some(),
                "{name}: the region still stands; {FIX}"
            );
            assert_as_off(&off, &on, &format!("{name}, lanes {lanes}; {FIX}"));
        }
    }
}

#[test]
fn edits_in_turn_leave_the_page_as_with_regions_off() {
    // Given / When
    let [(off, _), (on, _)] = edited(true, &[recolour, insert, retext, heighten, remove]);

    // Then
    assert_as_off(&off, &on, FIX);
}
