//! Which condition declined a positioned box put in with no kept layer
//! after it (`order_splice_previous.rs`): each is reported publicly as
//! `LayerUnanchored`, and told apart here through `LAST_UNANCHORED`.

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use super::{LAST_UNANCHORED, Unanchored};
use crate::document::Document;
use crate::splice_decline::SpliceDecline;
use crate::update::Viewport;

const VIEWPORT: Viewport = Viewport {
    width: 400.0,
    height: 300.0,
    scale: 1.0,
};
const CSS: &str = "body { margin: 0; } \
    .list { height: 60px; overflow: auto; } \
    .owner { position: relative; height: 20px; } \
    .owner.static { position: static; } \
    .cell { position: relative; height: 10px; } \
    .cell.raised { z-index: 1; } \
    .scroll { overflow: auto; height: 10px; }";

/// A list (scrolling when `scrolls`) holding one owner with `owner`
/// added to its class, updated.
fn page(scrolls: bool, owner: &str) -> (Document, NodeId) {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_stylesheet("t.css", CSS).expect("parses");
    let body = doc.body();
    let list = child(&mut doc, body, if scrolls { "list" } else { "" });
    let owner = child(&mut doc, list, &format!("owner {owner}"));
    doc.update(VIEWPORT).expect("updates");
    (doc, owner)
}

fn child(doc: &mut Document, parent: NodeId, class: &str) -> NodeId {
    let node = doc.create_element("div");
    doc.set_attribute(node, "class", class.trim());
    doc.append(parent, node);
    node
}

/// The condition named when a cell is appended to `owner` and the
/// document updated, after checking the update declined as unanchored.
fn declined_for(doc: &mut Document, owner: NodeId) -> Option<Unanchored> {
    LAST_UNANCHORED.with(|last| last.set(None));
    child(doc, owner, "cell");
    doc.update(VIEWPORT).expect("updates");
    let reason = doc.update_counts().splice_decline;
    assert_eq!(reason, Some(SpliceDecline::LayerUnanchored));
    LAST_UNANCHORED.with(std::cell::Cell::get)
}

#[test]
fn a_cell_put_into_the_last_owner_of_a_scroller_is_spliced_with_the_thumb_moved_after_it() {
    // Given: the list's thumb follows the owner's box
    let (mut doc, owner) = page(true, "");

    // When
    child(&mut doc, owner, "cell");
    doc.update(VIEWPORT).expect("updates");

    // Then: the debug build checks the spliced order against a walk
    let counts = doc.update_counts();
    assert_eq!(
        (
            counts.order_walks,
            counts.order_splices,
            counts.splice_decline
        ),
        (0, 1, None),
        "the thumb is moved after the cell (kept_order_thumbs.rs)"
    );
}

#[test]
fn a_cell_put_into_an_in_flow_owner_is_declined_for_its_parent() {
    // Given
    let (mut doc, owner) = page(false, "static");

    // When, Then
    assert_eq!(
        declined_for(&mut doc, owner),
        Some(Unanchored::InFlowParent)
    );
}

#[test]
fn a_cell_after_a_kept_cell_rooting_a_context_is_declined_for_it() {
    // Given
    let (mut doc, owner) = page(false, "");
    child(&mut doc, owner, "cell raised");
    doc.update(VIEWPORT).expect("updates");

    // When, Then
    assert_eq!(
        declined_for(&mut doc, owner),
        Some(Unanchored::StackedBefore)
    );
}

#[test]
fn a_cell_after_a_kept_in_flow_scroller_is_declined_for_it_before_its_thumb_is_read() {
    // Given: the scroller's thumb lies in the owner's run too
    let (mut doc, owner) = page(false, "");
    child(&mut doc, owner, "scroll");
    doc.update(VIEWPORT).expect("updates");

    // When, Then
    assert_eq!(
        declined_for(&mut doc, owner),
        Some(Unanchored::StackedBefore)
    );
}

#[test]
fn a_cell_appended_to_the_root_element_is_spliced_after_its_frame() {
    // Given: the root box (slot 0) roots the page's context, though not
    // positioned; its kept child, the body, holds nothing stacked
    let (mut doc, _) = page(false, "static");
    let root = doc.parent(doc.body()).expect("the root element");

    // When
    LAST_UNANCHORED.with(|last| last.set(None));
    child(&mut doc, root, "cell");
    doc.update(VIEWPORT).expect("updates");

    // Then
    let counts = doc.update_counts();
    assert_eq!((counts.order_splices, counts.splice_decline), (1, None));
}
