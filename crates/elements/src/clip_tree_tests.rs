use super::ClipTree;

#[test]
#[should_panic(expected = "slot 1 has clip parent 0 but is not among its dependents")]
fn freeing_a_slot_missing_from_its_parents_group_is_refused() {
    // Given: slot 1's parent is 0, whose group does not hold it
    let mut tree = ClipTree {
        parent: vec![None, Some(0)].into(),
        depth: vec![0, 1].into(),
        dependents: vec![Vec::new(), Vec::new()].into(),
    };

    // When
    tree.spliced(2, &[], std::iter::once(1));
}

#[test]
fn freeing_a_slot_and_its_parent_together_leaves_both_groups_empty() {
    // Given: 0 above 1 above 2
    let mut tree = ClipTree {
        parent: vec![None, Some(0), Some(1)].into(),
        depth: vec![0, 1, 2].into(),
        dependents: vec![vec![1], vec![2], Vec::new()].into(),
    };

    // When: 1 freed before its child 2
    tree.spliced(3, &[], [1, 2].into_iter());

    // Then
    assert!(tree.dependents.iter().all(Vec::is_empty), "{tree:?}");
    assert_eq!(*tree.parent, [None, None, None]);
}

/// Box 0 above boxes `1..=rows`, each in flow.
fn list(rows: usize) -> ClipTree {
    let parent: Vec<Option<usize>> = std::iter::once(None)
        .chain((1..=rows).map(|_| Some(0)))
        .collect();
    ClipTree {
        depth: parent
            .iter()
            .map(|above| usize::from(above.is_some()))
            .collect::<Vec<_>>()
            .into(),
        dependents: super::grouped(&parent).into(),
        parent: parent.into(),
    }
}

/// A panic naming the first slot whose group is not its dependents in
/// slot order, as [`ClipTree::of`] makes them from the parents.
fn assert_groups_in_slot_order(tree: &ClipTree) {
    let parent: Vec<Option<usize>> = tree.parent.iter().copied().collect();
    let expected = super::grouped(&parent);
    let found: Vec<&[usize]> = (0..tree.len()).map(|slot| tree.dependents(slot)).collect();
    assert_eq!(found, expected, "groups out of step with parents: {tree:?}");
}

#[test]
fn freeing_every_row_of_a_long_list_reads_each_group_entry_a_bounded_number_of_times() {
    // Given: 3000 rows under one box, freed first to last, as a search
    // matching nothing frees them; a shift per row moves 4.5 million.
    // The count is reported by the code it measures: taking the slots
    // out one at a time counts its shifts and fails here, but extra
    // work inside the group pass that does not add to the count passes.
    let rows = 3000;
    let mut tree = list(rows);
    super::VISITED.with(|visited| visited.set(0));

    // When
    tree.spliced(rows + 1, &[], 1..=rows);

    // Then
    let visited = super::VISITED.with(std::cell::Cell::get);
    assert!(
        (rows..=2 * rows).contains(&visited),
        "{visited} group entries moved or read freeing {rows} rows, not between {rows} and \
         twice that: leaving must read each entry and be linear \
         (clip_tree.rs `spliced`); reproduce with `cargo xtask test`"
    );
    assert_eq!(tree.dependents(0), &[] as &[usize]);
}

#[test]
fn freeing_rows_out_of_order_from_two_groups_keeps_the_rest_in_slot_order() {
    // Given: 0 above 1 and 2; 1 above 3..=7; 2 above 8..=12
    let mut parent = vec![None, Some(0), Some(0)];
    parent.extend((3..=7).map(|_| Some(1)));
    parent.extend((8..=12).map(|_| Some(2)));
    let mut tree = ClipTree {
        depth: [0, 1, 1]
            .into_iter()
            .chain([2; 10])
            .collect::<Vec<_>>()
            .into(),
        dependents: super::grouped(&parent).into(),
        parent: parent.into(),
    };

    // When: a scattered, unsorted set freed
    tree.spliced(13, &[], [11, 3, 7, 9, 5].into_iter());

    // Then
    assert_eq!(tree.dependents(1), &[4, 6]);
    assert_eq!(tree.dependents(2), &[8, 10, 12]);
    assert_eq!((tree.parent(5), tree.depth(5)), (None, 0));
    assert_groups_in_slot_order(&tree);
}

#[test]
fn rows_added_and_freed_in_one_splice_leave_groups_in_slot_order() {
    // Given: 0 above 1..=6
    let mut tree = list(6);

    // When: 2 and 5 freed while 7 and 8 are put in below 1 and 0, then
    // freed slot 2 put back below 1 while 6 is freed
    tree.spliced(9, &[(7, 1), (8, 0)], [5, 2].into_iter());
    tree.spliced(9, &[(2, 1)], std::iter::once(6));

    // Then
    assert_eq!(tree.dependents(0), &[1, 3, 4, 8]);
    assert_eq!(tree.dependents(1), &[2, 7]);
    assert_eq!((tree.parent(2), tree.depth(2)), (Some(1), 2));
    assert_groups_in_slot_order(&tree);
}

#[test]
fn every_row_freed_then_put_back_gives_the_tree_it_started_as() {
    // Given
    let rows = 40;
    let mut tree = list(rows);

    // When
    tree.spliced(rows + 1, &[], 1..=rows);
    let added: Vec<(usize, usize)> = (1..=rows).map(|slot| (slot, 0)).collect();
    tree.spliced(rows + 1, &added, std::iter::empty());

    // Then
    assert_eq!(tree, list(rows));
}
