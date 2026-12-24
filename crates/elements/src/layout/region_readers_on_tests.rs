//! Regions on, layout readers (E559 P2 slice 6): what each reader of an
//! element's place answers for a region's members is what it answers
//! with regions off: `Painted::border_box` and `padding_origin` (read by
//! events capture, the hover fill box and the a11y tree), the a11y tree,
//! and the a11y mirror, whose bounds are relative to the node above
//! (`a11y_mirror_bounds.rs`, read through boxes' slots). Each also after
//! an edit removes a member, whose entries must go.

use vapors_dom::{Dom, NodeId as DomNode};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::layout::lane_page::{VIEWPORT, element};

/// Where a failure here points, and how to rerun it.
const FIX: &str = "a region member's place must be read through its root's record (decision B: member to root, \
    layout/region_held.rs); reproduce: cargo nextest run -p vapors-elements layout::region::readers_on";

const CSS: &str = "body { margin: 0 } .card { width: 200px; padding: 3px } \
    .text { padding: 2px 4px } .line { margin: 1px 6px; padding: 1px 2px 3px 5px; border-left: 2px solid; border-top: 1px solid } \
    .hide { visibility: hidden }";

/// A page laid out with regions `with_regions`, lanes `lanes`: `div.card >
/// div.text > (div.line "one" > div.line "inner", div.line "two",
/// div.line.hide "three")`, each line a named `note`, the text block a
/// `group` hinted as a region root. Returns the document, the text
/// block, and the lines in tree order.
fn page(with_regions: bool, by_lane: bool) -> (Document, DomNode, Vec<DomNode>) {
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let card = element(&mut doc, body, "card", None);
    let text = element(&mut doc, card, "text", None);
    named(&mut doc, text, "group", "text");
    doc.arena
        .get_mut(text, "hint")
        .element_mut()
        .expect("an element")
        .region_hint = true;
    let one = element(&mut doc, text, "line", Some("one"));
    let inner = element(&mut doc, one, "line", Some("inner"));
    let rest = [("line", "two"), ("line hide", "three")]
        .map(|(class, words)| element(&mut doc, text, class, Some(words)));
    let lines = [vec![one, inner], rest.to_vec()].concat();
    for (at, &line) in lines.iter().enumerate() {
        named(&mut doc, line, "note", &format!("line {at}"));
    }
    doc.add_stylesheet("page.css", CSS).expect("parses");
    doc.boxes.regions_off = !with_regions;
    doc.boxes.lanes_off = !by_lane;
    doc.update(VIEWPORT).expect("updates");
    (doc, text, lines)
}

/// Gives `node` the role `role` and the name `name`.
fn named(doc: &mut Document, node: DomNode, role: &str, name: &str) {
    doc.set_attribute(node, "role", role);
    doc.set_attribute(node, "aria-label", name);
}

/// The pages with regions off and on, lanes `lanes`, each edited by
/// `edit` (given the document and the lines) and updated again; the
/// region stands on the second, so each comparison reads members.
fn pair(by_lane: bool, edit: impl Fn(&mut Document, &[DomNode])) -> [(Document, Vec<DomNode>); 2] {
    [false, true].map(|with_regions| {
        let (mut doc, text, lines) = page(with_regions, by_lane);
        edit(&mut doc, &lines);
        doc.update(VIEWPORT).expect("updates");
        let stands = doc.boxes.regions.record(text).is_some();
        assert_eq!(
            stands, with_regions,
            "the region stands with regions on alone, lanes {by_lane}; {FIX}"
        );
        (doc, lines)
    })
}

/// No edit.
fn unedited(_: &mut Document, _: &[DomNode]) {}

/// Removes the second top line, "two".
fn without_two(doc: &mut Document, lines: &[DomNode]) {
    doc.remove(lines[2]);
}

/// Each line's border box and padding origin.
fn positions(doc: &Document, lines: &[DomNode]) -> Vec<String> {
    let painted = doc.painted().expect("painted");
    let place = |&line: &DomNode| {
        format!(
            "{line:?} {:?} {:?}",
            painted.border_box(line),
            painted.padding_origin(line)
        )
    };
    lines.iter().map(place).collect()
}

#[test]
fn each_members_border_box_and_padding_origin_are_as_with_regions_off() {
    for lanes in [false, true] {
        for edit in [unedited, without_two] {
            // Given
            let [(off, lines), (on, _)] = pair(lanes, edit);

            // When / Then
            let want = positions(&off, &lines);
            assert!(
                want.iter().filter(|p| p.contains("Some(BoxRect")).count() >= 3,
                "{want:?}"
            );
            assert_eq!(positions(&on, &lines), want, "lanes {lanes}; {FIX}");
        }
    }
}

#[test]
fn the_members_stand_in_a_region_while_read() {
    // Given
    let (on, text, lines) = page(true, true);

    // Then: the readers above are reading members, not boxes
    let members = on.region_member_rects(text).expect("the region stands");
    assert_eq!(members.len(), lines.len(), "{FIX}");
}

#[test]
fn the_a11y_tree_is_as_with_regions_off() {
    for lanes in [false, true] {
        for edit in [unedited, without_two] {
            // Given
            let [(off, _), (on, _)] = pair(lanes, edit);

            // When
            let (want, got) = (
                off.ax_tree().expect("a tree"),
                on.ax_tree().expect("a tree"),
            );

            // Then
            assert!(
                format!("{want:?}").contains("line 1"),
                "the tree holds the members: {want:?}"
            );
            assert_eq!(
                format!("{got:?}"),
                format!("{want:?}"),
                "lanes {lanes}; {FIX}"
            );
        }
    }
}

#[test]
fn the_a11y_mirror_is_as_with_regions_off() {
    for lanes in [false, true] {
        for edit in [unedited, without_two] {
            // Given
            let [(off, _), (on, _)] = pair(lanes, edit);

            // When
            let want = off.ax_mirror_snapshot().expect("a snapshot");
            let got = on.ax_mirror_snapshot().expect("a snapshot");

            // Then
            assert!(
                format!("{want:?}").contains("line 1"),
                "the mirror holds the members: {want:?}"
            );
            assert_eq!(
                format!("{got:?}"),
                format!("{want:?}"),
                "lanes {lanes}; {FIX}"
            );
        }
    }
}
