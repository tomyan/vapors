//! Rows removed in runs, in any order and in several disjoint runs, each
//! held to a full restyle of the same tree, and counted: a removed run
//! starts at most two sibling walks, from the siblings that survive on
//! either side of it (`restyle_removed_count.rs`).

use vapors_dom::{Dom, NodeId};

use super::keyed_tests::{SELECTORS, assert_fresh, mounted, row};
use super::removed_count::taken;
use crate::document::Document;
use crate::test_rows::viewport;

/// Which rows go: runs of adjacent rows.
const PATTERNS: [(&str, &[usize]); 7] = [
    ("every row", &[0, 1, 2, 3, 4, 5]),
    // the third row becomes the second: the second survivor after the run
    ("the first row", &[0]),
    ("one inner run", &[1, 2, 3, 4]),
    ("a run at the end", &[4, 5]),
    ("two runs", &[0, 1, 3, 4]),
    ("three single rows", &[0, 2, 4]),
    ("all but one", &[0, 1, 3, 4, 5]),
];

/// The keyed sibling tests' selectors and two more: a reach of two
/// siblings, and a pseudo-class reaching both ways.
fn selectors() -> impl Iterator<Item = (&'static str, &'static str)> {
    SELECTORS.into_iter().chain([
        (".r + .r + .r", ".q + .q + .q"),
        (".r:only-child", ".q:only-child"),
    ])
}

/// `gone` removed in ascending, descending and interleaved order.
fn orders(gone: &[usize]) -> [(&'static str, Vec<usize>); 3] {
    let mut interleaved: Vec<usize> = gone.iter().copied().step_by(2).collect();
    interleaved.extend(gone.iter().copied().skip(1).step_by(2).rev());
    [
        ("ascending", gone.to_vec()),
        ("descending", gone.iter().rev().copied().collect()),
        ("interleaved", interleaved),
    ]
}

/// How many runs of adjacent rows `gone` holds.
fn runs(gone: &[usize]) -> usize {
    gone.iter()
        .filter(|&&at| at == 0 || !gone.contains(&(at - 1)))
        .count()
}

fn remove_in(doc: &mut Document, rows: &[NodeId], order: &[usize]) {
    for &at in order {
        doc.remove(rows[at]);
    }
}

/// Runs `then` after each pattern removed in each order under `css`.
fn each_removal(css: &str, then: impl Fn(&mut Document, &[NodeId], &str, usize)) {
    for (pattern, gone) in PATTERNS {
        for (order_name, order) in orders(gone) {
            let (mut doc, _, rows) = mounted(css);
            let _ = taken();
            remove_in(&mut doc, &rows, &order);
            then(
                &mut doc,
                &rows,
                &format!("{css}: {pattern}, {order_name}"),
                runs(gone),
            );
        }
    }
}

#[test]
fn rows_removed_in_runs_in_any_order_restyle_as_a_full_restyle_does() {
    for (matching, other) in selectors() {
        for subject in [matching, other] {
            each_removal(
                &format!("{subject} {{ color: rgb(1 2 3); }}"),
                |doc, _, case, _| {
                    assert_fresh(doc, case);
                },
            );
        }
    }
}

#[test]
fn a_removed_run_starts_at_most_two_sibling_walks() {
    for (matching, _) in selectors() {
        each_removal(
            &format!("{matching} {{ color: rgb(1 2 3); }}"),
            |doc, _, case, runs| {
                doc.update(viewport()).expect("updates");
                let (walks, marked) = taken();
                assert!(
                    walks <= 2 * runs,
                    "{case}: {walks} sibling walks ({marked} marks) for {runs} removed runs; \
                 see crates/elements/src/restyle_children.rs; reproduce: \
                 cargo nextest run -p vapors-elements removed_runs"
                );
            },
        );
    }
}

#[test]
fn rows_removed_then_a_row_inserted_in_one_update_restyle_as_a_full_restyle_does() {
    for (matching, _) in selectors() {
        // Given
        let css = format!("{matching} {{ color: rgb(1 2 3); }}");
        let (mut doc, list, rows) = mounted(&css);

        // When: a run goes, then a row comes in where it was
        remove_in(&mut doc, &rows, &[2, 1]);
        let new = row(&mut doc);
        doc.insert_before(list, new, Some(rows[3]));

        // Then
        assert_fresh(&mut doc, &format!("{css}: removed then inserted"));
    }
}

#[test]
fn a_surviving_row_whose_class_changes_beside_a_removed_run_restyles_as_a_full_restyle_does() {
    for (matching, _) in selectors() {
        for (survivor, write_first) in [(3, false), (0, true)] {
            // Given
            let css = format!("{matching} {{ color: rgb(1 2 3); }}");
            let (mut doc, _, rows) = mounted(&css);

            // When: the run's neighbour leaves the key, before or after the run goes
            if write_first {
                doc.set_attribute(rows[survivor], "class", "q");
            }
            remove_in(&mut doc, &rows, &[1, 2]);
            if !write_first {
                doc.set_attribute(rows[survivor], "class", "q");
            }

            // Then
            assert_fresh(&mut doc, &format!("{css}: row {survivor} rekeyed"));
        }
    }
}

#[test]
fn rows_removed_and_then_their_list_restyle_as_a_full_restyle_does() {
    for (matching, _) in selectors() {
        // Given
        let css = format!("{matching} {{ color: rgb(1 2 3); }}");
        let (mut doc, list, rows) = mounted(&css);

        // When
        remove_in(&mut doc, &rows, &[1, 2, 3]);
        doc.remove(list);

        // Then
        assert_fresh(&mut doc, &format!("{css}: the list removed after its rows"));
    }
}

#[test]
fn rows_removed_then_a_row_moved_in_one_update_restyle_as_a_full_restyle_does() {
    for (matching, _) in selectors() {
        // Given
        let css = format!("{matching} {{ color: rgb(1 2 3); }}");
        let (mut doc, list, rows) = mounted(&css);

        // When: a run goes, then the last row moves to the front
        remove_in(&mut doc, &rows, &[1, 2]);
        doc.insert_before(list, rows[5], Some(rows[0]));

        // Then
        assert_fresh(&mut doc, &format!("{css}: removed then moved"));
    }
}
