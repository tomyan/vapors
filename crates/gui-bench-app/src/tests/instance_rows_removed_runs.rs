//! Search steps that remove order rows, mounted node-free at 40 rows:
//! each removed run of rows starts at most two sibling walks (counted by
//! `Document::e712_removal_marks_taken`), the rows that stay keep their
//! roots, each step styles every shown row as a fresh mount of its
//! search does, and the damage is declined as on main.
use super::instance_rows_node_free::assert_styles_match;
use super::instance_rows_order::order_row_roots;
use crate::app::{Mounted, mount_node_free};
use crate::headless::refresh;
use vapors_dom::NodeId;
use vapors_elements::Document;

const FIX: &str = "see crates/elements/src/restyle_children.rs; reproduce: cargo nextest run -p vapors-gui-bench-app --features e712-diag removed_runs";

pub(super) const ROWS: usize = 40;

pub(super) fn mounted() -> Mounted {
    let mounted = mount_node_free(ROWS);
    refresh(&mounted);
    mounted
}

fn roots(mounted: &Mounted) -> Vec<NodeId> {
    order_row_roots(&mounted.document.borrow())
}

/// `text` typed and laid out; the sibling walks and marks the removals
/// took, and the runs of adjacent rows removed.
fn search(mounted: &Mounted, text: &str) -> ((usize, usize), usize) {
    let before = roots(mounted);
    let _ = Document::e712_removal_marks_taken();
    mounted.search.set(text.into());
    refresh(mounted);
    let after = roots(mounted);
    let gone: Vec<bool> = before.iter().map(|root| !after.contains(root)).collect();
    let runs = (0..gone.len())
        .filter(|&at| gone[at] && (at == 0 || !gone[at - 1]))
        .count();
    (Document::e712_removal_marks_taken(), runs)
}

#[test]
fn typing_z_starts_at_most_two_sibling_walks_for_its_one_removed_run() {
    // Given
    let mounted = mounted();

    // When
    let ((walks, marked), runs) = search(&mounted, "z");

    // Then
    assert_eq!(runs, 1, "every row goes in one run\n{FIX}");
    assert!(
        walks <= 2,
        "{walks} sibling walks ({marked} marks) for one removed run\n{FIX}"
    );
}

#[test]
fn typing_n_starts_at_most_two_sibling_walks_per_removed_run() {
    // Given
    let mounted = mounted();

    // When
    let ((walks, marked), runs) = search(&mounted, "n");

    // Then
    assert!(
        runs >= 2,
        "the fixture removes disjoint runs: {runs}\n{FIX}"
    );
    assert!(
        (1..=2 * runs).contains(&walks),
        "{walks} sibling walks ({marked} marks) for {runs} runs: none means the removals marked nothing over node-free rows\n{FIX}"
    );
}

#[test]
fn rows_a_search_keeps_keep_their_roots() {
    // Given
    let mounted = mounted();
    let before = roots(&mounted);

    // When
    let _ = search(&mounted, "n");

    // Then
    let after = roots(&mounted);
    assert!(
        !after.is_empty() && after.len() < before.len(),
        "type n keeps some rows\n{FIX}"
    );
    let kept: Vec<NodeId> = before
        .into_iter()
        .filter(|root| after.contains(root))
        .collect();
    assert_eq!(after, kept, "a kept row has a new root, or moved\n{FIX}");
}

#[test]
fn each_search_step_styles_every_shown_row_as_a_fresh_mount_of_its_search_does() {
    // Given
    let mounted = mounted();

    for text in ["n", "z", "", "n", ""] {
        // When
        let _ = search(&mounted, text);

        // Then
        let fresh = crate::app::mount_with(ROWS, false);
        fresh.search.set(text.into());
        refresh(&fresh);
        assert_styles_match(&mounted, &fresh, &format!("search {text:?}"));
    }
}

/// Each step's damage on main: declined, and why. A search step changes
/// the list's height, which moves the page's scroll frames and draws in
/// full; a change that gave known damage here would fail this test and
/// need a coverage check in its place.
const DECLINED: [(&str, &str); 2] = [("n", "FramesMoved"), ("z", "FramesMoved")];

#[test]
fn a_search_step_declines_damage_as_main_does() {
    for (text, declined) in DECLINED {
        // Given
        let mounted = mounted();
        let drawn = mounted
            .document
            .borrow()
            .painted()
            .expect("painted")
            .revision();

        // When
        let _ = search(&mounted, text);

        // Then
        let doc = mounted.document.borrow();
        let known = doc
            .painted()
            .expect("painted")
            .damage_since(drawn)
            .is_some();
        let decline = doc
            .update_counts()
            .damage_decline
            .map(|why| format!("{why:?}"));
        assert!(
            !known,
            "search {text:?}: known damage, no longer declined\n{FIX}"
        );
        assert_eq!(decline.as_deref(), Some(declined), "search {text:?}\n{FIX}");
    }
}
