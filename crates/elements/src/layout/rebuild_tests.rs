use taffy::{LayoutInput, LayoutOutput, RunMode};
use vapors_dom::NodeId;

use super::changed::ancestor_slots;
use super::*;
use crate::layout::LayoutBox;
use crate::layout::slots::tests::tree;

/// A cache entry, a laid-out width and a hoisted box, as a box keeps
/// after layout.
fn laid_out(layout_box: &mut LayoutBox) {
    let input = LayoutInput {
        run_mode: RunMode::PerformLayout,
        ..LayoutInput::HIDDEN
    };
    layout_box.cache.store(&input, LayoutOutput::HIDDEN);
    layout_box.layout.size.width = 10.0;
    layout_box.hoisted.push(1);
    assert!(!layout_box.cache.is_empty(), "the cache holds the entry");
}

/// Nodes 1 > 2 > 3, each box laid out.
fn chain() -> Placed {
    let mut placed = Placed::default()
        .slots
        .place(tree(&[(1, &[1]), (2, &[2]), (3, &[])]));
    placed.boxes.iter_mut().for_each(laid_out);
    placed
}

#[test]
fn the_ancestor_slots_are_those_of_the_ancestors_holding_a_box_nearest_first() {
    // Given
    let placed = chain();

    // When: node 3's ancestors, nodes 2 and 1, and node 9 with no box
    let slots = ancestor_slots(&placed, [NodeId(2), NodeId(9), NodeId(1)].into_iter());

    // Then
    assert_eq!(slots, [1, 0]);
}

/// Puts `boxes`, node `root`'s subtree, into `placed`, with no kept
/// placeholder.
fn put(placed: &mut Placed, (root, boxes): (u64, Vec<LayoutBox>), taken: &mut Taken) {
    let mut scratch = BuildScratch::new();
    scratch.boxes = boxes;
    let kept = rustc_hash::FxHashMap::default();
    placed.put_subtree(
        (NodeId(root), &mut scratch),
        &kept,
        (taken, &mut Vec::new()),
    );
}

/// Builds node 2's subtree again in `placed` as `built`.
fn rebuilt_at_node_2(placed: &mut Placed, built: &[(u64, &[usize])]) -> Taken {
    let mut taken = Taken::default();
    placed.take_subtree(1, &mut taken);
    put(placed, (2, tree(built)), &mut taken);
    placed.free_taken(&taken);
    taken
}

#[test]
fn a_new_key_in_a_freed_slot_starts_with_an_empty_cache_layout_and_hoisted_list() {
    // Given: node 3's laid-out box leaves slot 2, then node 4 takes it
    let mut placed = chain();
    rebuilt_at_node_2(&mut placed, &[(2, &[])]);
    let taken = rebuilt_at_node_2(&mut placed, &[(2, &[1]), (4, &[])]);
    assert_eq!(placed.slots.of(Key::Element(NodeId(4))), Some(2));

    // When
    lend_subtree(&mut placed, 1, &taken, &|_| true);

    // Then
    let fresh = &placed.boxes[2];
    assert!(fresh.cache.is_empty(), "cache");
    assert!(fresh.hoisted.is_empty(), "hoisted");
    assert!(fresh.layout.size.width == 0.0, "layout");
}

/// How many children `fan` gives node 1: enough that the freed slots'
/// order in the hash map is not ascending (seen: without the sort in
/// `Taken::unclaimed` the test below fails).
const FANNED: usize = 64;

/// Node 1 with `FANNED` children, nodes 2 on, each in the slot after
/// the one before.
fn fan() -> Placed {
    let children: Vec<usize> = (1..=FANNED).collect();
    let mut spec: Vec<(u64, &[usize])> = vec![(1, &children)];
    spec.extend((2..).take(FANNED).map(|node| (node, &[][..])));
    Placed::default().slots.place(tree(&spec))
}

#[test]
fn the_freed_slots_are_given_in_ascending_order() {
    // Given: node 1's subtree taken out, its children in slots 1 on
    let mut placed = fan();
    let mut taken = Taken::default();
    placed.take_subtree(0, &mut taken);

    // When: node 1 is built again with no child
    put(&mut placed, (1, tree(&[(1, &[])])), &mut taken);
    let freed: Vec<usize> = (taken.unclaimed().into_iter())
        .map(|(slot, _)| slot)
        .collect();

    // Then
    let ascending: Vec<usize> = (1..=FANNED).collect();
    assert_eq!(freed, ascending);
}

#[test]
#[should_panic(
    expected = "the subtree of NodeId(2) was put with no box: expected its root's first; \
                the slots taken out and not yet put back are [(1, Element(NodeId(2))), (2, Element(NodeId(3)))]"
)]
fn a_subtree_put_with_no_box_is_refused_naming_the_slots_taken_out() {
    // Given: node 2's subtree taken out of slots 1 and 2
    let mut placed = chain();
    let mut taken = Taken::default();
    placed.take_subtree(1, &mut taken);

    // When: it is put back as nothing
    put(&mut placed, (2, Vec::new()), &mut taken);
}

#[test]
#[should_panic(
    expected = "the subtree of NodeId(2) was put with a first box that stands for the kept \
                box in slot 1: expected its root's, built again"
)]
fn a_subtree_put_with_a_kept_box_for_its_root_is_refused_naming_its_slot() {
    // Given: node 2's box kept in slot 1
    let mut placed = chain();
    let mut scratch = BuildScratch::new();
    scratch.boxes = tree(&[(2, &[])]);
    let kept = FxHashMap::from_iter([(0, 1)]);

    // When: a subtree is put whose first box stands for it
    let mut taken = Taken::default();
    placed.put_subtree(
        (NodeId(2), &mut scratch),
        &kept,
        (&mut taken, &mut Vec::new()),
    );
}

#[test]
fn removed_roots_keep_edit_order_and_visit_last_children_first() {
    // Given
    let mut placed = Placed::default().slots.place(tree(&[
        (1, &[1, 4]),
        (2, &[2, 3]),
        (3, &[]),
        (4, &[]),
        (5, &[5, 6]),
        (6, &[]),
        (7, &[]),
    ]));
    let mut taken = Taken::default();
    let arena = crate::arena::Arena::default();

    let edits = crate::layout::child_edits::Edits {
        removed: vec![4, 1],
        inserted: Vec::new(),
        new_children: rustc_hash::FxHashSet::default(),
    };

    // When
    placed.take_edited(0, (&edits, &arena), &mut taken);

    // Then
    let freed: Vec<_> = taken
        .unclaimed()
        .into_iter()
        .map(|(slot, _)| slot)
        .collect();
    assert_eq!(freed, [0, 4, 6, 5, 1, 3, 2]);
}
