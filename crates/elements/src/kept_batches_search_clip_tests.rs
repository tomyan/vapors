//! E380: rows removed from a framed lane whose rows a clip cuts short of
//! the view. The lane's ends and edges are those of the view cut to the
//! rows' clip (`Frames::lane_seen`), so a row the removal moves into the
//! clip is searched. Every case draws with the debug check
//! (`assert_candidates`, `assert_same`) active, which panics when the steps
//! found are not a full search's.

use vapors_dom::{Dom, NodeId};
use vapors_scene::Rect;

use crate::document::Document;
use crate::update::Viewport;

/// The 320 x 320 CSS pixel page at `scale`.
fn viewport(scale: f32) -> Viewport {
    Viewport {
        width: 320.0,
        height: 320.0,
        scale,
    }
}

/// The same page's device pixels.
fn view(scale: f32) -> Rect {
    Rect::new(0.0, 0.0, 320.0 * scale, 320.0 * scale)
}

const PAGE: &str = "body { margin: 0; } .head { height: 40px; } \
    .row { height: 2px; background-color: #e5e7eb; } .row.odd { background-color: #6366f1; } \
    .after { height: 30px; background-color: #f59e0b; }";

/// How a case's lane is clipped and nested.
pub(super) struct Case {
    pub(super) name: &'static str,
    /// Style for `.outer` (wraps the list) and `.list`.
    pub(super) css: &'static str,
    /// Device pixels a CSS pixel makes.
    pub(super) scale: f32,
    /// Whether the list sits in `.outer`.
    pub(super) nested: bool,
    /// Rows to take out, by their place among the 40, in one update.
    pub(super) removed: &'static [usize],
    /// `UpdateCounts::batch_steps_sorted_again` after the update: 0 where
    /// the steps are patched at the lane's ends, which the click-filter's
    /// row changes depend on; 1 where the update takes an end row of the
    /// lane out or the lane's height follows its rows, and the steps are sorted
    /// again (`KeptBatches::lanes_moved`). Measured with the fix.
    pub(super) sorted_again: usize,
}

const CLIPPED: &str = ".list { height: 60px; overflow: hidden; }";

const CASES: &[Case] = &[
    Case {
        name: "adjacent rows inside a clip the rows overflow",
        css: CLIPPED,
        scale: 1.0,
        nested: false,
        removed: &[3, 4],
        sorted_again: 0,
    },
    Case {
        name: "adjacent rows below the clip",
        css: CLIPPED,
        scale: 1.0,
        nested: false,
        removed: &[30, 31],
        sorted_again: 1,
    },
    Case {
        name: "rows apart",
        css: CLIPPED,
        scale: 1.0,
        nested: false,
        removed: &[3, 7],
        sorted_again: 0,
    },
    Case {
        name: "the first visible row",
        css: CLIPPED,
        scale: 1.0,
        nested: false,
        removed: &[0],
        sorted_again: 1,
    },
    Case {
        name: "the last visible row",
        css: CLIPPED,
        scale: 1.0,
        nested: false,
        removed: &[29],
        sorted_again: 0,
    },
    Case {
        name: "rows straddling the clip edge",
        css: ".list { height: 61px; overflow: hidden; }",
        scale: 1.0,
        nested: false,
        removed: &[29, 30],
        sorted_again: 0,
    },
    Case {
        name: "a clip that shows nothing",
        css: ".list { height: 0; overflow: hidden; }",
        scale: 1.0,
        nested: false,
        removed: &[3, 4],
        sorted_again: 0,
    },
    Case {
        name: "an auto-height list",
        css: ".list { overflow: hidden; }",
        scale: 1.0,
        nested: false,
        removed: &[3, 4],
        sorted_again: 1,
    },
    Case {
        name: "a 300 px list the rows do not overflow",
        css: ".list { height: 300px; overflow: hidden; }",
        scale: 1.0,
        nested: false,
        removed: &[3, 4],
        sorted_again: 0,
    },
    Case {
        name: "a clip inside a smaller clip",
        css: ".outer { height: 50px; overflow: hidden; } .list { height: 60px; overflow: hidden; }",
        scale: 1.0,
        nested: true,
        removed: &[3, 4],
        sorted_again: 0,
    },
];

/// A page of a head, the list of 40 rows (in `.outer` when `nested`) and a
/// sibling after it, updated and drawn once.
pub(super) fn page(case: &Case) -> (Document, NodeId, Vec<NodeId>) {
    let mut doc = Document::new(vapors_text::FontSystem::bundle_only());
    doc.add_stylesheet("p.css", &format!("{PAGE} {}", case.css))
        .expect("parses");
    let under = |doc: &mut Document, parent: NodeId, class: &str| {
        let node = doc.create_element("div");
        doc.set_attribute(node, "class", class);
        doc.append(parent, node);
        node
    };
    let body = doc.body();
    under(&mut doc, body, "head");
    let parent = if case.nested {
        under(&mut doc, body, "outer")
    } else {
        body
    };
    let list = under(&mut doc, parent, "list");
    let rows = (0..40)
        .map(|i| under(&mut doc, list, if i % 2 == 1 { "row odd" } else { "row" }))
        .collect();
    under(&mut doc, body, "after");
    draw(&mut doc, case.scale);
    (doc, list, rows)
}

/// `doc` updated and its kept batches made for the view.
pub(super) fn draw(doc: &mut Document, scale: f32) {
    let painted = doc.update(viewport(scale)).expect("updates");
    _ = painted.kept_batches(view(scale));
}

/// Panics, naming `case`, when the kept batches of `doc`'s last paint are
/// not the scene batched afresh: the same answer in a build without the
/// debug checks (`assert_same`, `assert_candidates`).
pub(super) fn assert_kept_is_fresh(doc: &Document, case: &Case) {
    let painted = doc.painted().expect("painted");
    let kept = painted.kept_batches(view(case.scale));
    let fresh = painted.fresh_batches(view(case.scale));
    assert!(
        kept.batched.batches == fresh.batched.batches,
        "{}: the kept batches are not the scene batched afresh",
        case.name
    );
    assert_eq!(
        kept.batched.culled, fresh.batched.culled,
        "{}: culled",
        case.name
    );
    assert_eq!(kept.frames, fresh.frames, "{}: frames", case.name);
}

#[test]
fn rows_removed_from_a_clipped_lane_are_batched_as_a_fresh_search_batches_them() {
    for case in CASES {
        // Given
        let (mut doc, _, rows) = page(case);

        // When
        for &at in case.removed {
            doc.remove(rows[at]);
        }
        draw(&mut doc, case.scale);

        // Then
        assert_kept_is_fresh(&doc, case);
        let sorted_again = doc.update_counts().batch_steps_sorted_again;
        assert_eq!(
            sorted_again, case.sorted_again,
            "{}: steps sorted again",
            case.name
        );
    }
}

#[path = "kept_batches_search_clip_edits_tests.rs"]
mod edits;
