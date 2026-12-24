//! Region records reused in alike subtrees (E559 P2, E606-RU, option 2
//! (A)): a card alike to an earlier one takes a copy of the earlier
//! card's record, members mapped by position, in place of an
//! evaluation, only when its members are alike for layout: the same
//! count and shape, each styled the same, each text the same. Every
//! page is as with regions off.

use vapors_dom::NodeId as DomNode;
use vapors_text::FontSystem;

use crate::document::Document;
use crate::layout::lane_page::element;
use crate::layout::region::parity::assert_as_off;
use crate::update::Viewport;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "a region root is given an alike root's record only when its members are alike for layout \
    (layout/region_reuse.rs); reproduce: cargo nextest run -p vapors-elements layout::region::reuse";

const VIEWPORT: Viewport = Viewport {
    width: 300.0,
    height: 200.0,
    scale: 1.0,
};

const CSS: &str = "body { margin: 0 } .row { display: flex } .card { padding: 4px } .line { padding: 2px } .wide { padding: 6px }";

/// One card per entry under body, `div.card` (hinted) holding a
/// `div.<class>` line per (class, text), regions `on`.
fn cards(each: &[&[(&str, &str)]], on: bool) -> Document {
    cards_with(each, |doc| doc.boxes.regions_off = !on)
}

/// As `cards`, with `switches` set before the first update.
fn cards_with(each: &[&[(&str, &str)]], switches: impl FnOnce(&mut Document)) -> Document {
    page(each, false, switches)
}

/// As `cards_with`, each card `in_rows` (a `div.row` of its own) or
/// under body.
pub(super) fn page(
    each: &[&[(&str, &str)]],
    in_rows: bool,
    switches: impl FnOnce(&mut Document),
) -> Document {
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    for lines in each {
        let parent = if in_rows {
            element(&mut doc, body, "row", None)
        } else {
            body
        };
        let card = element(&mut doc, parent, "card", None);
        hint(&mut doc, card);
        for (class, text) in *lines {
            element(&mut doc, card, class, Some(text));
        }
    }
    doc.add_stylesheet("page.css", CSS).expect("parses");
    switches(&mut doc);
    doc.update(VIEWPORT).expect("updates");
    doc
}

fn hint(doc: &mut Document, node: DomNode) {
    doc.arena
        .get_mut(node, "hint")
        .element_mut()
        .expect("an element")
        .region_hint = true;
}

/// The records copied laying out `each` with regions on, after checking
/// both cards stand and the page is as with regions off.
fn copies(each: &[&[(&str, &str)]]) -> usize {
    let (off, on) = (cards(each, false), cards(each, true));
    assert_eq!(
        on.boxes.regions.records().count(),
        each.len(),
        "every card a region; {FIX}"
    );
    assert_as_off(&off, &on, FIX);
    on.boxes.region_counts.copies
}

#[test]
fn two_equal_cards_in_rows_copy_one_record() {
    // Given: a row alike to an earlier one copies its card's record
    let card: &[(&str, &str)] = &[("line", "Ada")];
    let on = page(&[card, card], true, |doc| doc.boxes.regions_off = false);
    let off = page(&[card, card], true, |doc| doc.boxes.regions_off = true);

    // Then
    assert_as_off(&off, &on, FIX);
    assert_eq!(on.boxes.region_counts.copies, 1, "{FIX}");
}

#[test]
fn two_equal_cards_copy_one_record() {
    // Given
    let card: &[(&str, &str)] = &[("line", "Ada"), ("line", "Lovelace")];

    // When
    let copied = copies(&[card, card]);

    // Then
    assert_eq!(copied, 1, "{FIX}");
}

#[test]
fn cards_whose_member_text_differs_copy_none() {
    // Given
    let (first, second): (&[(&str, &str)], &[(&str, &str)]) = (
        &[("line", "Ada")],
        &[("line", "Ada Lovelace, who wrote the first program")],
    );

    // When
    let copied = copies(&[first, second]);

    // Then
    assert_eq!(copied, 0, "{FIX}");
}

#[test]
fn cards_whose_member_style_differs_copy_none() {
    // Given
    let (first, second): (&[(&str, &str)], &[(&str, &str)]) =
        (&[("line", "Ada")], &[("line wide", "Ada")]);

    // When
    let copied = copies(&[first, second]);

    // Then
    assert_eq!(copied, 0, "{FIX}");
}

#[test]
fn cards_whose_member_count_differs_copy_none() {
    // Given
    let (first, second): (&[(&str, &str)], &[(&str, &str)]) =
        (&[("line", "Ada")], &[("line", "Ada"), ("line", "Ada")]);

    // When
    let copied = copies(&[first, second]);

    // Then
    assert_eq!(copied, 0, "{FIX}");
}

#[test]
fn with_reuse_off_equal_cards_are_each_evaluated() {
    // Given: each card in a row of its own, which alike would copy whole
    let card: &[(&str, &str)] = &[("line", "Ada")];

    // When
    let doc = page(&[card, card], true, |doc| {
        doc.boxes.regions_off = false;
        doc.boxes.region_reuse_off = true;
    });

    // Then
    assert_eq!(doc.boxes.region_counts.copies, 0, "{FIX}");
}

#[test]
#[should_panic(expected = "a kept region record must be the one a fresh evaluation makes")]
fn a_kept_record_unlike_a_fresh_one_fails_the_debug_check() {
    // Given: the kept records, as a fresh evaluation makes them
    let card: &[(&str, &str)] = &[("line", "Ada")];
    let doc = cards(&[card, card], true);
    let (mut records, mut contents) = (
        crate::node_map::NodeMap::default(),
        crate::node_map::NodeMap::default(),
    );
    for record in doc.boxes.regions.records() {
        records.insert(record.root, record.clone());
        contents.insert(
            record.root,
            doc.boxes
                .regions
                .content(record.root)
                .expect("content")
                .clone(),
        );
    }
    let mut kept = (*doc.boxes.regions).clone();

    // When: one kept member is taller than the fresh one
    let root = doc.boxes.regions.records().last().expect("a record").root;
    kept.record_mut(root).members[0].size[1] += 3.0;

    // Then
    kept.assert_as_fresh(&Some((records, contents)));
}

#[test]
fn cards_whose_member_text_differs_start_no_member_walk() {
    // Given: each card in a row, so rows and roots both look alike up
    let (first, second): (&[(&str, &str)], &[(&str, &str)]) =
        (&[("line", "Ada")], &[("line", "Bob")]);

    // When
    let doc = page(&[first, second], true, |doc| doc.boxes.regions_off = false);

    // Then: their fingerprints differ, so neither is walked
    assert_eq!(doc.boxes.region_counts.member_walks, 0, "{FIX}");
    assert_eq!(doc.boxes.region_counts.copies, 0, "{FIX}");
}
