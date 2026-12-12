use super::positions_of_sorted;

/// A small deterministic generator, so a failing case can be rerun.
fn next(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    *state >> 33
}

fn labels(n: usize, state: &mut u64) -> Vec<u64> {
    let mut at = 0;
    (0..n)
        .map(|_| {
            at += 1 + next(state) % 1000;
            at
        })
        .collect()
}

#[test]
fn every_subset_of_a_list_is_found_where_a_binary_search_finds_it() {
    // Given: lists of many lengths and, from each, random subsets of many sizes
    let mut state = 7;
    for n in [1, 2, 3, 4, 5, 8, 9, 31, 32, 33, 100, 1000] {
        let labels = labels(n, &mut state);
        for _ in 0..40 {
            let keep = next(&mut state) % (n as u64 + 1);
            let wanted: Vec<u64> = labels
                .iter()
                .copied()
                .filter(|_| next(&mut state) % (n as u64 + 1) < keep)
                .collect();

            // When
            let found = positions_of_sorted(&labels, &wanted);

            // Then
            let expected: Vec<usize> = wanted
                .iter()
                .map(|l| labels.binary_search(l).unwrap())
                .collect();
            assert_eq!(found, expected, "n {n}, wanted {wanted:?}");
        }
    }
}

#[test]
fn the_first_the_last_and_all_of_the_labels_are_found() {
    let mut state = 3;
    let labels = labels(50, &mut state);
    assert_eq!(positions_of_sorted(&labels, &labels[..1]), vec![0]);
    assert_eq!(positions_of_sorted(&labels, &labels[49..]), vec![49]);
    assert_eq!(
        positions_of_sorted(&labels, &labels),
        (0..50).collect::<Vec<_>>()
    );
    assert_eq!(positions_of_sorted(&labels, &[]), Vec::<usize>::new());
}

#[test]
#[should_panic(expected = "names no step of the kept paint order")]
fn a_label_that_names_no_step_is_refused_naming_it() {
    positions_of_sorted(&[10, 20, 30], &[20, 25]);
}

#[test]
#[should_panic(expected = "names no step of the kept paint order")]
fn a_label_past_the_last_is_refused() {
    positions_of_sorted(&[10, 20, 30], &[31]);
}
