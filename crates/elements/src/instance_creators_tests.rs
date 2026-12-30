//! The mount's creator (`create_keyed`) and the materialise's
//! (`create_keyed_in`) are kept apart so the mount's callees keep one
//! caller; these tests hold the elements the two make alike.

use vapors_dom::{KeyWinners, NodeId, StyleKey, Winners};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::node::Element;

const FIX: &str = "create_keyed and create_keyed_in (Element::keyed and keyed_compact, KeyedTexts::of and \
    compact_of) must build alike; see crates/elements/src/instance_materialise.rs; reproduce: cargo nextest run \
    -p vapors-elements instance::materialise::creators_tests";

static KEY: StyleKey = StyleKey {
    site: "crates/elements/tests/instance_creators.wisp:1",
    scope: None,
    tag: "span",
    classes: &["cell"],
    toggles: &[],
    attributes: &[("title", "a cell"), ("data-kind", "plain")],
    style: None,
    bound: &[],
    winners: vapors_dom::Winners::Unanalysed,
};

/// A key both refusals answer: an empty class name (its shape
/// refusal), and compiled winners, which a sheet added from Rust makes
/// the sheets refuse (`rust_sheets.rs` `keyed_refusal`).
static REFUSED_KEY: StyleKey = StyleKey {
    site: "crates/elements/tests/instance_creators.wisp:2",
    classes: &["cell", ""],
    winners: Winners::Compiled(&NO_WINNERS),
    ..KEY
};

static NO_WINNERS: KeyWinners = KeyWinners {
    sheets: &[],
    base: &[],
    conditional: &[],
    blocked_by: &[],
    own: None,
};

fn element(doc: &Document, node: NodeId) -> &Element {
    doc.arena
        .get(node, "creators test")
        .element()
        .expect("an element")
}

#[test]
fn the_materialises_keyed_element_is_the_mounts() {
    // Given: a document and a reserved slot
    let mut doc = Document::new(FontSystem::bundle_only());
    let reserved = doc.arena.reserve(doc.body(), 1);

    // When: each creator makes an element of the key
    let mounted = doc.create_keyed(&KEY);
    let materialised = doc.create_keyed_in(&KEY, reserved);

    // Then: the same tag, key, attributes and refusals
    let (a, b) = (element(&doc, mounted), element(&doc, materialised));
    assert_eq!(materialised, reserved, "the reserved id is kept\n{FIX}");
    assert_eq!(a.tag, b.tag, "tag\n{FIX}");
    assert!(
        a.key.zip(b.key).is_some_and(|(x, y)| std::ptr::eq(x, y)),
        "key\n{FIX}"
    );
    assert!(a.attributes.same(&b.attributes), "attributes\n{FIX}");
    assert_eq!(a.attributes.get("title"), Some("a cell"), "{FIX}");
    assert_eq!(a.refused, b.refused, "refusals\n{FIX}");
}

#[test]
fn the_materialises_refusals_are_the_mounts() {
    // Given: a sheet added from Rust, and a reserved slot
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_stylesheet("added.css", ".other { color: red; }")
        .expect("parses");
    let reserved = doc.arena.reserve(doc.body(), 1);

    // When: each creator makes an element of the refused key
    let mounted = doc.create_keyed(&REFUSED_KEY);
    let materialised = doc.create_keyed_in(&REFUSED_KEY, reserved);

    // Then: both refusals, in the same words
    let (a, b) = (element(&doc, mounted), element(&doc, materialised));
    assert_eq!(
        a.refused.len(),
        2,
        "the shape and the sheet refuse: {:?}\n{FIX}",
        a.refused
    );
    assert_eq!(a.refused, b.refused, "refusals\n{FIX}");
}
