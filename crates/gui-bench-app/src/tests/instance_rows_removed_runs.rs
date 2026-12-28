//! Search steps that remove order rows, mounted node-free at 40 rows:
//! each removed run of rows starts at most two sibling walks (counted by
//! `Document::e712_removal_marks_taken`), the rows that stay keep their
//! roots, each step styles every shown row as a fresh mount of its
//! search does, and the damage covers every row that went or moved.
use super::instance_rows_node_free::assert_styles_match;
use crate::app::{Mounted, mount_node_free};
use crate::dashboard::WINDOW;
use crate::headless::refresh;
use vapors_dom::NodeId;
use vapors_elements::Document;

const FIX: &str = "see crates/elements/src/restyle_children.rs; reproduce: cargo nextest run -p vapors-gui-bench-app --features e712-diag removed_runs";

const ROWS: usize = 40;

fn mounted() -> Mounted {
    let mounted = mount_node_free(ROWS);
    refresh(&mounted);
    mounted
}

fn roots(mounted: &Mounted) -> Vec<NodeId> {
    mounted.document.borrow().node_free_root_ids()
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
        walks <= 2 * runs,
        "{walks} sibling walks ({marked} marks) for {runs} runs\n{FIX}"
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
        let fresh = crate::app::mount_with(ROWS, true);
        fresh.search.set(text.into());
        refresh(&fresh);
        assert_styles_match(&mounted, &fresh, &format!("search {text:?}"));
    }
}

/// The part of `node`'s border box inside the window, as
/// `[left, top, right, bottom]`, if any.
fn shown_box(mounted: &Mounted, node: NodeId) -> Option<[f32; 4]> {
    let doc = mounted.document.borrow();
    let rect = doc.painted()?.border_box(node)?;
    let (left, top) = (rect.x.max(0.0), rect.y.max(0.0));
    let (right, bottom) = (
        (rect.x + rect.width).min(WINDOW.0),
        (rect.y + rect.height).min(WINDOW.1),
    );
    (left < right && top < bottom).then_some([left, top, right, bottom])
}

/// Whether `rects` hold the corners, 1 px in, and the centre of `shown`.
fn covered(rects: &[vapors_scene::Rect], shown: [f32; 4]) -> bool {
    let [left, top, right, bottom] = shown;
    let points = [
        (left + 1.0, top + 1.0),
        (right - 1.0, top + 1.0),
        (left + 1.0, bottom - 1.0),
        (right - 1.0, bottom - 1.0),
        (f32::midpoint(left, right), f32::midpoint(top, bottom)),
    ];
    points.iter().all(|&(x, y)| {
        rects
            .iter()
            .any(|r| r.left <= x && x <= r.right && r.top <= y && y <= r.bottom)
    })
}

/// Main's damage for each step: declined, and why, or known (`None`).
/// A step whose list changes height moves the page's scroll frames,
/// which declines damage and draws in full.
const DAMAGE: [(&str, Option<&str>); 2] = [("n", Some("FramesMoved")), ("z", Some("FramesMoved"))];

/// The damage of `text`'s step from a fresh mount: the rects, or why
/// the step declined to give any; and each row's shown box before.
fn damage_of(
    text: &str,
) -> (
    Mounted,
    Vec<(NodeId, Option<[f32; 4]>)>,
    Result<Vec<vapors_scene::Rect>, String>,
) {
    let mounted = mounted();
    let before = roots(&mounted)
        .into_iter()
        .map(|root| (root, shown_box(&mounted, root)))
        .collect();
    let drawn = mounted
        .document
        .borrow()
        .painted()
        .expect("painted")
        .revision();
    let _ = search(&mounted, text);
    let doc = mounted.document.borrow();
    let damage = doc
        .painted()
        .expect("painted")
        .damage_since(drawn)
        .map(<[_]>::to_vec);
    let decline = format!(
        "{:?}",
        doc.update_counts()
            .damage_decline
            .expect("a declined paint says why")
    );
    drop(doc);
    (mounted, before, damage.ok_or(decline))
}

#[test]
fn a_search_step_damages_every_shown_row_that_went_or_moved_or_declines_as_main_does() {
    for (text, declined) in DAMAGE {
        // Given, when
        let (mounted, before, damage) = damage_of(text);

        // Then: declined as on main, or covering each row that went or moved
        assert_eq!(
            damage.as_ref().err().map(String::as_str),
            declined,
            "search {text:?}\n{FIX}"
        );
        let Ok(damage) = damage else { continue };
        for (root, old) in before {
            let new = roots(&mounted)
                .contains(&root)
                .then(|| shown_box(&mounted, root))
                .flatten();
            for shown in [old, new].into_iter().flatten().filter(|_| new != old) {
                assert!(
                    covered(&damage, shown),
                    "search {text:?}: row box {shown:?} outside the damage\n{FIX}"
                );
            }
        }
    }
}
