//! The member comparison itself (E606-RU2): the fingerprint keeps
//! roots whose text differs from the walk, so the walk's own refusals
//! are pinned here, called directly on two cards.

use vapors_dom::NodeId as DomNode;
use vapors_text::FontSystem;

use super::reuse::{fingerprint, members_alike};
use crate::document::Document;
use crate::layout::boxes::Source;
use crate::layout::lane_page::element;
use crate::update::Viewport;

const VIEWPORT: Viewport = Viewport {
    width: 300.0,
    height: 200.0,
    scale: 1.0,
};

/// Two cards under body, each a `div.<class>` line per (class, text),
/// styled and laid out with regions off; the document and both cards.
fn two(first: &[(&str, &str)], second: &[(&str, &str)]) -> (Document, [DomNode; 2]) {
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let cards = [first, second].map(|lines| {
        let card = element(&mut doc, body, "card", None);
        for (class, text) in lines {
            element(&mut doc, card, class, Some(text));
        }
        card
    });
    doc.add_stylesheet("page.css", ".line { padding: 2px } .wide { padding: 6px }")
        .expect("parses");
    doc.update(VIEWPORT).expect("updates");
    (doc, cards)
}

/// Whether the two cards' members are alike, and whether they hash alike.
fn compared(first: &[(&str, &str)], second: &[(&str, &str)]) -> (bool, bool) {
    let (doc, [a, b]) = two(first, second);
    let kept = doc.kept.as_ref().expect("styled");
    let source = Source {
        arena: &doc.arena,
        used: &kept.used,
        images: &doc.images,
        text_marks: None,
        regions_on: false,
        guard_built: crate::layout::region::nested::GuardBuilt::default(),
        rows: None,
    };
    (
        members_alike(&source, a, b),
        fingerprint(&source, a) == fingerprint(&source, b),
    )
}

#[test]
fn equal_cards_are_alike_and_hash_alike() {
    // Given / When
    let (alike, hashed) = compared(&[("line", "Ada")], &[("line", "Ada")]);

    // Then
    assert!(alike && hashed);
}

#[test]
fn cards_whose_text_differs_are_not_alike_nor_hash_alike() {
    // Given / When
    let (alike, hashed) = compared(&[("line", "Ada")], &[("line", "Bob")]);

    // Then
    assert!(!alike && !hashed);
}

#[test]
fn cards_whose_member_style_differs_hash_alike_but_are_not_alike() {
    // Given / When
    let (alike, hashed) = compared(&[("line", "Ada")], &[("line wide", "Ada")]);

    // Then
    assert!(!alike && hashed);
}

#[test]
fn cards_whose_member_count_differs_are_not_alike_nor_hash_alike() {
    // Given / When
    let (alike, hashed) = compared(&[("line", "Ada")], &[("line", "Ada"), ("line", "Ada")]);

    // Then
    assert!(!alike && !hashed);
}
