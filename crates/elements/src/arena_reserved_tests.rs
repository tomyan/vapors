//! A node-free instance's reserved ids freed with its root (E712), as
//! freeing each alone would free them: in the same removal, each id
//! stale at once, their slots reused in the same order, and an id whose
//! slot no longer holds that root's reservation (it holds a node, or
//! another root's) refused, naming it.

use vapors_dom::instance::{
    Create, Record, RecordBuilder, Template, TemplateElement, TemplateKind, TemplateNode,
};
use vapors_dom::{Dom, NodeId, StyleKey};
use vapors_text::FontSystem;

use super::{State, generation_of, id, index_of};
use crate::document::Document;
use crate::node::{Element, Kind, Node};

/// Where a failure here points, and how to rerun it.
const FIX: &str = "see crates/elements/src/arena_reserved.rs (free_reserved, the reserved ids Arena::free frees with a root); reproduce: cargo nextest run -p vapors-elements --features e712-node-free arena::reserved_tests";

static ROW: StyleKey = key(&["row"]);
static CELL: StyleKey = key(&["cell"]);

const fn key(classes: &'static [&'static str]) -> StyleKey {
    StyleKey {
        site: "crates/elements/tests/arena_reserved.wisp:1",
        scope: None,
        tag: "div",
        classes,
        toggles: &[],
        attributes: &[],
        style: None,
        bound: &[],
        winners: vapors_dom::Winners::Unanalysed,
    }
}

const fn element(key: &'static StyleKey, parent: Option<u16>) -> TemplateNode {
    TemplateNode {
        parent,
        kind: TemplateKind::Element(TemplateElement {
            key,
            create: Create::Keyed,
            hover_fill: false,
            region_root: false,
            bound: &[],
            toggles: &[],
        }),
    }
}

/// `<div class="row">` holding three cells, the last inside the second.
static TEMPLATE: Template = Template {
    site: "crates/elements/tests/arena_reserved.wisp",
    nodes: &[
        element(&ROW, None),
        element(&CELL, Some(0)),
        element(&CELL, Some(0)),
        element(&CELL, Some(2)),
    ],
};

fn record() -> Record {
    RecordBuilder::new(0, 0).finish()
}

/// A node-free document holding `rows` instances under its body: the
/// document and each root with its reserved ids, root first.
fn page(rows: usize) -> (Document, Vec<Vec<NodeId>>) {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.set_node_free_proof(true);
    let body = doc.body();
    let mut instances = Vec::new();
    for _ in 0..rows {
        let root = doc.mount_instance(&TEMPLATE, record());
        doc.append(body, root);
        let mut ids = vec![root];
        ids.extend(doc.reserved_ids(root));
        instances.push(ids);
    }
    (doc, instances)
}

#[test]
fn removing_a_node_free_root_frees_its_reserved_ids_in_the_roots_one_free() {
    // Given
    let (mut doc, instances) = page(1);
    let before = doc.arena.frees.get();

    // When
    doc.remove(instances[0][0]);

    // Then: one call for the root, none for each of its three ids
    assert_eq!(doc.arena.frees.get() - before, 1, "{FIX}");
}

#[test]
fn a_removed_roots_reserved_ids_are_stale_at_once_and_no_other_instances_are() {
    // Given
    let (mut doc, instances) = page(2);
    let live = doc.live_nodes();

    // When: before any update
    doc.remove(instances[0][0]);

    // Then
    for &freed in &instances[0] {
        assert!(
            !doc.arena.contains(freed),
            "{freed:?} still names a slot\n{FIX}"
        );
    }
    for &kept in &instances[1] {
        assert!(
            doc.arena.contains(kept),
            "{kept:?} was freed with another root\n{FIX}"
        );
    }
    assert_eq!(doc.reserved_slots(), 3, "{FIX}");
    assert_eq!(doc.live_nodes(), live - 1, "{FIX}");
}

#[test]
#[should_panic(expected = "tag: node NodeId(")]
fn a_read_of_a_reserved_id_after_its_root_was_removed_panics_naming_the_read() {
    // Given
    let (mut doc, instances) = page(1);
    doc.remove(instances[0][0]);

    // When
    let _ = doc.tag(instances[0][2]);
}

#[test]
fn a_removed_roots_slots_are_reused_last_reserved_first_and_the_root_last() {
    // Given
    let (mut doc, instances) = page(1);
    let freed = &instances[0];

    // When
    doc.remove(freed[0]);
    let made: Vec<NodeId> = (0..freed.len())
        .map(|_| doc.create_element("div"))
        .collect();

    // Then: each slot again, its generation one on, in the order freeing
    // the root and then each id in template order leaves them on the
    // free list, taken last first
    let expected: Vec<NodeId> = (freed.iter().rev())
        .map(|&old| id(index_of(old), generation_of(old) + 1))
        .collect();
    assert_eq!(made, expected, "{FIX}");
}

#[test]
#[should_panic(expected = "tag: node NodeId(")]
fn a_read_of_a_freed_reserved_id_while_another_instance_holds_ids_panics_naming_the_read() {
    // Given: ids still reserved, so the read looks its id up as reserved
    let (mut doc, instances) = page(2);
    doc.remove(instances[0][0]);

    // When
    let _ = doc.tag(instances[0][2]);
}

#[test]
fn a_refusal_partway_leaves_the_ids_before_it_freed_and_counted() {
    // Given: a root whose second listed id's slot was given a node
    let (mut doc, instances) = page(1);
    let ids = &instances[0];
    doc.arena
        .fill(ids[2], Node::new(Kind::Element(Element::new("div"))));
    let reserved = doc.reserved_slots();

    // When
    let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| doc.remove(ids[0])));

    // Then: the first id freed and counted, the third still reserved
    assert!(refused.is_err(), "the release took a node's slot\n{FIX}");
    assert!(!doc.arena.contains(ids[1]), "{FIX}");
    assert!(doc.arena.contains(ids[3]), "{FIX}");
    assert_eq!(doc.reserved_slots(), reserved - 1, "{FIX}");
}

#[test]
#[should_panic(expected = "but its slot holds a node")]
fn a_reserved_id_whose_slot_holds_a_node_is_refused_when_its_root_is_freed() {
    // Given: a root still listing an id whose slot was given a node
    let (mut doc, instances) = page(1);
    let listed = instances[0][2];
    doc.arena
        .fill(listed, Node::new(Kind::Element(Element::new("div"))));

    // When
    doc.remove(instances[0][0]);
}

#[test]
#[should_panic(expected = "but its slot holds template node 1 of the instance rooted in slot")]
fn a_reserved_id_whose_slot_holds_another_roots_reservation_is_refused_when_its_root_is_freed() {
    // Given: a root listing an id whose slot names another instance's
    // root: no Dom call makes one, so the slot is set here
    let (mut doc, instances) = page(2);
    let (listed, other) = (instances[0][2], instances[1][0]);
    doc.arena.slots[index_of(listed) as usize].state = State::Reserved {
        root: index_of(other),
        index: 1,
    };

    // When
    doc.remove(instances[0][0]);
}

#[test]
#[should_panic(expected = "set_attribute: node")]
fn after_a_compact_row_is_made_ordinary_a_mutation_of_a_removed_id_panics_naming_the_mutation() {
    // Given: a compact row made ordinary, so no id is reserved but the
    // document has mounted compact, and a node removed from it
    let (mut doc, instances) = page(1);
    doc.set_attribute(instances[0][1], "data-n", "1");
    assert_eq!(doc.arena.reserved(), 0, "the row is ordinary\n{FIX}");
    let body = doc.body();
    let div = doc.create_element("div");
    doc.insert_before(body, div, None);
    doc.remove(div);

    // When: make_ordinary_for checks the id, naming the mutation
    doc.set_attribute(div, "title", "x");
}
