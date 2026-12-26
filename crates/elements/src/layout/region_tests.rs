use vapors_dom::{Dom, NodeId as DomNode};

use super::{Mismatch, Refused};
use crate::document::Document;
use crate::layout::lane_page::{VIEWPORT, element, page};

/// Where a failure here points, and how to rerun it.
const FIX: &str = "see crates/elements/src/layout/region.rs; reproduce: cargo nextest run -p vapors-elements layout::region";

/// A refusal, naming the member.
type Reason = fn(DomNode) -> Refused;

const CSS: &str = ".root { width: 200px; padding: 4px } .a { padding: 3px 5px } \
    .b { margin-top: 6px } .c { width: 50px; height: 20px; padding-left: 2px }";

/// `div.root > (div.a "one", div.b > (div.c, "two"))` styled by `CSS`
/// and `extra`: the root and members a, b, c.
fn region_page(extra: &str) -> (Document, DomNode, [DomNode; 3]) {
    let mut nodes = None;
    let doc = page(&format!("{CSS} {extra}"), |doc, body| {
        let root = element(doc, body, "root", None);
        let a = element(doc, root, "a", Some("one"));
        let b = element(doc, root, "b", None);
        let c = element(doc, b, "c", None);
        let two = doc.create_text("two");
        doc.append(b, two);
        nodes = Some((root, [a, b, c]));
    });
    let (root, members) = nodes.expect("built");
    (doc, root, members)
}

#[test]
fn a_plain_subtree_records_each_descendant_element_with_todays_border_box() {
    // Given
    let (doc, root, members) = region_page("");

    // When
    let record = doc
        .region_record(root)
        .expect("a plain subtree forms a region");

    // Then: members in tree order, c under b, each with the padding
    // `CSS` gives (left, right, top, bottom), and their rects rebuilt
    // from the root's equal to today's exactly
    let painted = doc.painted().expect("painted");
    let nodes: Vec<DomNode> = record.members.iter().map(|m| m.node).collect();
    assert_eq!(nodes, members.to_vec(), "{FIX}");
    let parents: Vec<Option<usize>> = record.members.iter().map(|m| m.parent).collect();
    assert_eq!(parents, vec![None, None, Some(1)], "{FIX}");
    let paddings: Vec<[f32; 4]> = record.members.iter().map(|m| m.padding).collect();
    assert_eq!(
        paddings,
        vec![[5.0, 5.0, 3.0, 3.0], [0.0; 4], [2.0, 0.0, 0.0, 0.0]],
        "{FIX}"
    );
    let today: Vec<crate::layout::BoxRect> = members.iter().map(|m| painted.rects[m]).collect();
    assert_eq!(record.rects(painted.rects[&root]), today, "{FIX}");
}

#[test]
fn the_check_accepts_a_record_built_from_todays_boxes_after_an_edit() {
    // Given: member c made wider (90 px content and 2 px padding)
    let (mut doc, root, [_, _, c]) = region_page(".wide { width: 90px }");
    doc.set_attribute(c, "class", "c wide");
    doc.update(VIEWPORT).expect("updates");

    // When
    let record = doc.region_record(root).expect("a region");

    // Then
    assert_eq!(doc.region_check(root, &record), Ok(()), "{FIX}");
    assert!(
        (record.members[2].size[0] - 92.0).abs() < 0.01,
        "{:?}; {FIX}",
        record.members[2]
    );
}

#[test]
fn the_check_names_a_member_whose_rect_is_not_its_boxs() {
    // Given: a record with member b moved 1 px
    let (doc, root, [_, b, _]) = region_page("");
    let mut record = doc.region_record(root).expect("a region");
    record.members[1].location[1] += 1.0;

    // When
    let checked = doc.region_check(root, &record);

    // Then
    assert_eq!(checked, Err(Mismatch::Member(b)), "{FIX}");
}

#[test]
fn the_check_names_a_member_whose_pointer_or_visibility_is_not_todays() {
    for flip in [
        |m: &mut super::Member| m.takes_pointer = !m.takes_pointer,
        |m: &mut super::Member| m.visible = !m.visible,
    ] {
        // Given: a record with member b's pointer or visibility flipped,
        // which no rect shows
        let (doc, root, [_, b, _]) = region_page("");
        let mut record = doc.region_record(root).expect("a region");
        flip(&mut record.members[1]);

        // When
        let checked = doc.region_check(root, &record);

        // Then
        assert_eq!(checked, Err(Mismatch::Member(b)), "{FIX}");
    }
}

#[test]
fn the_check_refuses_a_record_missing_a_member() {
    // Given
    let (doc, root, _) = region_page("");
    let mut record = doc.region_record(root).expect("a region");
    record.members.pop();

    // When / Then
    assert_eq!(
        doc.region_check(root, &record),
        Err(Mismatch::Members),
        "{FIX}"
    );
}

#[test]
fn a_member_needing_its_own_box_state_keeps_the_subtree_on_ordinary_boxes() {
    // Given: member c given each property that needs a box of its own
    let cases: [(&str, Reason); 8] = [
        (".c { position: relative; z-index: 1 }", Refused::Stacking),
        (".b { display: flex } .c { z-index: 1 }", Refused::Stacking),
        (".c { position: fixed }", Refused::Stacking),
        (".c { overflow: hidden }", Refused::Clips),
        (".c { overflow: auto }", Refused::Clips),
        (".c { outline: 1px solid red }", Refused::Outline),
        (".c { border-radius: 4px }", Refused::Rounded),
        (".c { box-shadow: 0 0 2px red }", Refused::Shadow),
    ];
    for (css, reason) in cases {
        let (doc, root, [_, _, c]) = region_page(css);

        // When
        let refused = doc.region_record(root);

        // Then: refused, naming c, and c still has its own box
        assert_eq!(refused, Err(reason(c)), "{css}; {FIX}");
        assert!(
            doc.painted().expect("painted").border_box(c).is_some(),
            "{css}; {FIX}"
        );
    }
}

#[test]
fn a_member_painted_by_a_box_content_painter_keeps_the_subtree_on_ordinary_boxes() {
    // Given: an input inside member b, a flex container (an input is
    // inline-block, laid out here only as a flex item, and needs a width)
    let mut input = None;
    let doc = page(
        &format!("{CSS} .b {{ display: flex }} input {{ width: 6em }}"),
        |doc, body| {
            let root = element(doc, body, "root", None);
            let b = element(doc, root, "b", None);
            let field = doc.create_element("input");
            doc.append(b, field);
            input = Some((root, field));
        },
    );
    let (root, field) = input.expect("built");

    // When / Then
    assert_eq!(
        doc.region_record(root),
        Err(Refused::Painter(field)),
        "{FIX}"
    );
}

#[test]
fn an_absolute_member_keeps_ordinary_boxes_as_a_layer() {
    // Given: c absolutely positioned, z-index auto
    let (doc, root, [_, _, c]) = region_page(".c { position: absolute; top: 0 }");

    // When / Then
    assert_eq!(doc.region_record(root), Err(Refused::Layer(c)), "{FIX}");
}

#[test]
fn the_check_refuses_a_record_formed_for_another_root() {
    // Given: two empty roots, a record formed for the second
    let mut built = None;
    let doc = page(CSS, |doc, body| {
        let first = element(doc, body, "root", None);
        let second = element(doc, body, "root", None);
        built = Some((first, second));
    });
    let (first, second) = built.expect("built");
    let record = doc.region_record(second).expect("a region");

    // When
    let checked = doc.region_check(first, &record);

    // Then: no member tells them apart, the root does
    assert_eq!(checked, Err(Mismatch::Root), "{FIX}");
}
