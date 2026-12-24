//! Subtrees a record cannot stand for keep their ordinary boxes and say
//! why: an inline member (no box of its own, hit through its parent's
//! text run), a root that clips or scrolls its members, and a record
//! that no longer forms when checked.

use vapors_dom::{Dom, NodeId as DomNode};

use super::{Mismatch, Refused};
use crate::document::Document;
use vapors_text::FontSystem;

use crate::layout::lane_page::{VIEWPORT, element, page};

/// Where a failure here points, and how to rerun it.
const FIX: &str = "see crates/elements/src/layout/region.rs; reproduce: cargo nextest run -p vapors-elements layout::region";

const CSS: &str = ".root { width: 200px } .a { height: 20px } .round { border-radius: 4px }";

/// `div.root > div.a "one"`, the root styled by `root_css` after `CSS`.
fn plain_page(root_css: &str) -> (Document, DomNode, DomNode) {
    let mut built = None;
    let doc = page(&format!("{CSS} .root {{ {root_css} }}"), |doc, body| {
        let root = element(doc, body, "root", None);
        let a = element(doc, root, "a", Some("one"));
        built = Some((root, a));
    });
    let (root, a) = built.expect("built");
    (doc, root, a)
}

#[test]
fn an_inline_member_keeps_the_subtree_on_ordinary_boxes() {
    // Given: div.root > div.a > ("one ", span "x"): the span is laid out
    // in a's text run, with no box of its own
    let mut built = None;
    let doc = page(CSS, |doc, body| {
        let root = element(doc, body, "root", None);
        let a = element(doc, root, "a", Some("one "));
        let span = doc.create_element("span");
        doc.append(a, span);
        let x = doc.create_text("x");
        doc.append(span, x);
        built = Some((root, span));
    });
    let (root, span) = built.expect("built");

    // When / Then
    assert_eq!(doc.region_record(root), Err(Refused::Inline(span)), "{FIX}");
}

#[test]
fn a_root_that_clips_or_scrolls_its_members_keeps_ordinary_boxes() {
    for root_css in ["overflow: hidden", "overflow: auto", "overflow-x: scroll"] {
        // Given
        let (doc, root, _) = plain_page(root_css);

        // When / Then
        assert_eq!(
            doc.region_record(root),
            Err(Refused::Clips(root)),
            "{root_css}; {FIX}"
        );
    }
}

#[test]
fn the_check_names_why_a_record_no_longer_forms() {
    // Given: a record, then its member given rounded corners
    let (mut doc, root, a) = plain_page("");
    let record = doc.region_record(root).expect("a region");
    doc.set_attribute(a, "class", "a round");
    doc.update(VIEWPORT).expect("updates");

    // When
    let checked = doc.region_check(root, &record);

    // Then
    assert_eq!(
        checked,
        Err(Mismatch::Refused(Refused::Rounded(a))),
        "{FIX}"
    );
}

#[test]
fn a_hidden_part_of_the_subtree_neither_refuses_nor_joins_the_record() {
    // Given: div.root > (div.a "one", div.menu > (div.pop, div.round)),
    // the menu display none, its children positioned and rounded
    let css = ".menu { display: none } .pop { position: absolute }";
    let mut built = None;
    let doc = page(&format!("{CSS} {css}"), |doc, body| {
        let root = element(doc, body, "root", None);
        let a = element(doc, root, "a", Some("one"));
        let menu = element(doc, root, "menu", None);
        element(doc, menu, "pop", None);
        element(doc, menu, "round", None);
        built = Some((root, a));
    });
    let (root, a) = built.expect("built");

    // When
    let record = doc
        .region_record(root)
        .expect("the hidden part has no boxes to refuse");

    // Then
    let nodes: Vec<DomNode> = record.members.iter().map(|m| m.node).collect();
    assert_eq!(nodes, vec![a], "{FIX}");
}

#[test]
fn a_root_never_laid_out_is_refused_as_not_laid_out() {
    // Given: a document built but never updated
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let root = element(&mut doc, body, "root", None);
    element(&mut doc, root, "a", Some("one"));

    // When / Then: unresolvable, not absent
    assert_eq!(doc.region_record(root), Err(Refused::NotLaidOut), "{FIX}");
}

#[test]
fn a_root_with_display_none_is_refused_as_hidden() {
    // Given
    let (doc, root, _) = plain_page("display: none");

    // When / Then: absent, not unresolvable
    assert_eq!(doc.region_record(root), Err(Refused::Hidden), "{FIX}");
}

#[test]
fn the_check_names_a_member_whose_rebuilt_rect_is_not_todays() {
    // Given: a record whose member is placed 1 px lower, checked only by
    // the rects it rebuilds
    let (doc, root, a) = plain_page("");
    let mut record = doc.region_record(root).expect("a region");
    record.members[0].location[1] += 1.0;

    // When
    let checked = doc.rects_check(&record);

    // Then
    assert_eq!(checked, Err(Mismatch::Member(a)), "{FIX}");
}

#[test]
fn an_element_added_after_the_last_update_refuses_the_record() {
    // Given: a child appended to the root, the document not updated since
    let (mut doc, root, _) = plain_page("");
    let added = element(&mut doc, root, "a", Some("two"));

    // When / Then: not passed over as if it were display: none
    assert_eq!(
        doc.region_record(root),
        Err(Refused::Unresolved(added)),
        "{FIX}"
    );
}

#[test]
fn a_display_none_member_is_passed_over_with_its_subtree() {
    // Given
    let (mut doc, root, a) = plain_page("");
    doc.set_attribute(a, "style", "display: none");
    doc.update(VIEWPORT).expect("updates");

    // When / Then
    assert_eq!(
        doc.region_record(root).map(|r| r.members.len()),
        Ok(0),
        "{FIX}"
    );
}

#[test]
fn display_contents_is_refused_before_a_record_could_pass_over_a_boxless_member() {
    // Given: div.root > div (display: contents) > div.a, the middle
    // element boxless with a painted child; the record refuses such a
    // member as Unplaced only if the style reader lets it through
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let root = element(&mut doc, body, "root", None);
    let gone = element(&mut doc, root, "gone", None);
    element(&mut doc, gone, "a", Some("one"));
    doc.add_stylesheet("page.css", ".gone { display: contents }")
        .expect("parses");

    // When
    let updated = doc.update(VIEWPORT);

    // Then: refused, naming display
    let refusal = format!("{:?}", updated.err().expect("display: contents is refused"));
    assert!(
        refusal.contains("display"),
        "display: contents is honoured now (refusal: {refusal}): pin region_record's Unplaced \
         refusal for it; {FIX}"
    );
}

#[test]
fn an_element_moved_under_the_root_after_the_last_update_refuses_the_record() {
    // Given: div.root > div.a, then div.other > div.x below it, laid out;
    // x then moved under the root, the document not updated since: x
    // keeps its style, its box and its place against its old parent
    let mut built = None;
    let mut doc = page(CSS, |doc, body| {
        let root = element(doc, body, "root", None);
        element(doc, root, "a", Some("one"));
        let other = element(doc, body, "root", None);
        let x = element(doc, other, "a", Some("two"));
        built = Some((root, x));
    });
    let (root, x) = built.expect("built");
    doc.append(root, x);

    // When / Then: its rebuilt rect is not today's
    assert_eq!(doc.region_record(root), Err(Refused::Misplaced(x)), "{FIX}");
}
