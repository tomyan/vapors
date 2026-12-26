//! A removal walks its subtree in node lists the document keeps between
//! removals: after the first, a removal makes none of its own (before
//! any accessibility take, after which `note_freed` lists its elements), and after
//! a large one the lists keep room for no more than an ordinary one needs.

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use crate::arena::walk_list::ROOM;
use crate::check::walk_lists;
use crate::document::Document;

/// `div > (div > (text, span), text)` under body.
fn subtree(doc: &mut Document) -> NodeId {
    let body = doc.body();
    let [root, inner, span] = ["div", "div", "span"].map(|tag| doc.create_element(tag));
    let [first, last] = ["a", "b"].map(|text| doc.create_text(text));
    for (parent, child) in [
        (body, root),
        (root, inner),
        (inner, first),
        (inner, span),
        (root, last),
    ] {
        doc.append(parent, child);
    }
    root
}

#[test]
fn a_removal_after_the_first_makes_no_node_list_for_its_subtree() {
    // Given: one subtree removed already
    let mut doc = Document::new(FontSystem::bundle_only());
    let first = subtree(&mut doc);
    doc.remove(first);
    let second = subtree(&mut doc);

    // When
    let made = walk_lists();
    doc.remove(second);

    // Then
    assert_eq!(
        walk_lists() - made,
        0,
        "Document::remove made a node list for its subtree walk"
    );
}

/// A div of `children` text nodes under body.
fn wide(doc: &mut Document, children: usize) -> NodeId {
    let body = doc.body();
    let root = doc.create_element("div");
    doc.append(body, root);
    for _ in 0..children {
        let text = doc.create_text("a");
        doc.append(root, text);
    }
    root
}

/// The ids the arena's two walk lists have room for.
fn rooms(doc: &Document) -> [usize; 2] {
    [doc.arena.walk.room(), doc.arena.stack.room()]
}

#[test]
fn a_removal_larger_than_the_kept_room_gives_back_what_it_grew() {
    // Given: a subtree of twice the room, which both lists grow past it for
    let mut doc = Document::new(FontSystem::bundle_only());
    let root = wide(&mut doc, 2 * ROOM);

    // When
    doc.remove(root);

    // Then: at least the room (`shrink_to` keeps that much), well under
    // what the walk grew
    let rooms = rooms(&doc);
    assert!(
        rooms.iter().all(|room| (ROOM..2 * ROOM).contains(room)),
        "the walk lists keep room for {rooms:?} ids, not about {ROOM}: put_back must shrink them"
    );
}

#[test]
fn an_ordinary_removal_after_a_large_one_walks_in_the_room_it_left() {
    // Given
    let mut doc = Document::new(FontSystem::bundle_only());
    let large = wide(&mut doc, 2 * ROOM);
    doc.remove(large);
    let left = rooms(&doc);
    let small = subtree(&mut doc);

    // When
    doc.remove(small);

    // Then: the same lists, neither grown nor shrunk
    assert_eq!(rooms(&doc), left, "a removal walked in lists of its own");
}
