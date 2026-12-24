//! Which subtrees become regions: the largest eligible ones, beside and
//! under ordinary boxes that stay (rounded siblings and parents).

use crate::layout::lane_page::{element, page};

/// Where a failure here points, and how to rerun it.
const FIX: &str = "see crates/elements/src/layout/region.rs; reproduce: cargo nextest run -p vapors-elements layout::region";

const CSS: &str = ".card { width: 200px; border-radius: 8px } .pill { border-radius: 4px; height: 10px } \
    .text { padding: 2px } .line { height: 10px }";

#[test]
fn a_plain_subtree_beside_a_rounded_sibling_under_a_rounded_parent_is_the_region() {
    // Given: div.card (rounded) > (div.text > (div.line, div.line), div.pill (rounded))
    let mut built = None;
    let doc = page(CSS, |doc, body| {
        let card = element(doc, body, "card", None);
        let text = element(doc, card, "text", None);
        element(doc, text, "line", Some("one"));
        element(doc, text, "line", Some("two"));
        let pill = element(doc, card, "pill", None);
        built = Some((card, text, pill));
    });
    let (card, text, pill) = built.expect("built");

    // When
    let roots = doc.region_roots(card);

    // Then: the text block only; the card and the pill keep their boxes
    assert_eq!(roots, vec![text], "{FIX}");
    let painted = doc.painted().expect("painted");
    assert!(
        painted.border_box(card).is_some() && painted.border_box(pill).is_some(),
        "{FIX}"
    );
}

#[test]
fn a_region_inside_a_region_is_not_counted_again() {
    // Given: div.text > div.text > div.line: all plain
    let mut built = None;
    let doc = page(CSS, |doc, body| {
        let outer = element(doc, body, "text", None);
        let inner = element(doc, outer, "text", None);
        element(doc, inner, "line", Some("x"));
        built = Some(outer);
    });
    let outer = built.expect("built");

    // When / Then: the outer one, which holds the inner
    assert_eq!(doc.region_roots(outer), vec![outer], "{FIX}");
}

#[test]
fn a_leaf_with_no_descendant_elements_is_no_region() {
    // Given: a card holding one plain line of text (the card, holding
    // the line, is a region; the line holds no element)
    let mut built = None;
    let doc = page(CSS, |doc, body| {
        let card = element(doc, body, "card", None);
        element(doc, card, "line", Some("only text"));
        built = Some(card);
    });
    let card = built.expect("built");

    // When / Then: the line has no members, so no region forms
    let line = doc.children(card)[0];
    assert_eq!(doc.region_roots(line), Vec::new(), "{FIX}");
}

#[test]
fn subtrees_beside_a_positioned_sibling_are_regions_and_the_sibling_keeps_its_box() {
    // Given: div.card > (div.text > div.line, div.lift (relative), div.text > div.line)
    let mut built = None;
    let doc = page(
        &format!("{CSS} .lift {{ position: relative; height: 10px }}"),
        |doc, body| {
            let card = element(doc, body, "card", None);
            let first = element(doc, card, "text", None);
            element(doc, first, "line", Some("one"));
            let lift = element(doc, card, "lift", None);
            let second = element(doc, card, "text", None);
            element(doc, second, "line", Some("two"));
            built = Some((card, first, lift, second));
        },
    );
    let (card, first, lift, second) = built.expect("built");

    // When
    let roots = doc.region_roots(card);

    // Then: both text blocks, in tree order; the lifted sibling stays a box
    assert_eq!(roots, vec![first, second], "{FIX}");
    assert!(
        doc.painted().expect("painted").border_box(lift).is_some(),
        "{FIX}"
    );
}
