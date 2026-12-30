//! Invalidation of compact rows from outside the row (T6): a change the
//! style pass sees at a later update, which refuses rows it admitted
//! before, makes those rows ordinary in that update with their ids kept,
//! their peers compact, no reserved id left behind, and the scene
//! selection off paints.

use vapors_dom::{Dom, NodeId};

use crate::document::Document;
use crate::update::Viewport;

use super::selected_page::{FIX, ROWS, add_rules, page_with, reserved_ids, scene, viewport};

/// A change applied after the first update, the same on both pages.
struct Trigger {
    case: &'static str,
    css: &'static str,
    global: &'static str,
    act: fn(&mut Document, &[NodeId]),
    /// The viewport of the update that follows the change.
    after: Viewport,
    /// How many rows, from the first, it refuses.
    refused: usize,
}

const TRIGGERS: [Trigger; 4] = [
    Trigger {
        case: "a class on the root",
        css: ".row.off { overflow: hidden; }",
        global: "",
        act: |doc, roots| doc.toggle_classes(roots[0], &[("off", true)]),
        after: viewport_const(),
        refused: 1,
    },
    Trigger {
        case: "a class on an ancestor",
        css: "",
        global: ".u .row { overflow: hidden; }",
        act: |doc, _| {
            let body = doc.body();
            doc.set_attribute(body, "class", "u");
        },
        after: viewport_const(),
        refused: ROWS,
    },
    Trigger {
        case: "a sheet added",
        css: "",
        global: "",
        act: |doc, _| add_rules(doc, ".row { overflow: hidden; }"),
        after: viewport_const(),
        refused: ROWS,
    },
    Trigger {
        case: "a viewport change across a media query",
        css: "@media (max-width: 150px) { .row { overflow: hidden; } }",
        global: "",
        act: |_, _| {},
        after: Viewport {
            width: 120.0,
            height: 100.0,
            scale: 1.0,
        },
        refused: ROWS,
    },
];

const fn viewport_const() -> Viewport {
    Viewport {
        width: 200.0,
        height: 100.0,
        scale: 1.0,
    }
}

#[test]
fn a_change_from_outside_the_row_makes_the_rows_it_refuses_ordinary_in_that_update() {
    for trigger in &TRIGGERS {
        invalidated(trigger);
    }
}

/// The trigger's page with selection on and off, each updated once,
/// and the selected page's roots, every row admitted.
fn updated_pages(trigger: &Trigger) -> (Document, Document, Vec<NodeId>, Vec<NodeId>) {
    let (mut ours, roots) = page_with(trigger.css, trigger.global, true);
    let (mut theirs, their_roots) = page_with(trigger.css, trigger.global, false);
    for doc in [&mut ours, &mut theirs] {
        doc.update(viewport()).expect("the first update");
    }
    let case = trigger.case;
    assert_eq!(
        ours.compact_counts().live,
        ROWS,
        "{case}: compact first\n{FIX}"
    );
    (ours, theirs, roots, their_roots)
}

fn invalidated(trigger: &Trigger) {
    let case = trigger.case;
    // Given
    let (mut ours, mut theirs, roots, their_roots) = updated_pages(trigger);
    let members: Vec<NodeId> = roots
        .iter()
        .map(|&root| reserved_ids(&ours, root)[0])
        .collect();

    // When
    (trigger.act)(&mut ours, &roots);
    (trigger.act)(&mut theirs, &their_roots);
    ours.update(trigger.after).expect("the change's update");
    theirs
        .update(trigger.after)
        .expect("the change's update, selection off");

    // Then: the refused rows ordinary in that update, ids kept, peers
    // compact, one reserved id per compact row left, the same scene
    let counts = ours.compact_counts();
    let (refused, live) = (trigger.refused, ROWS - trigger.refused);
    assert_eq!(
        (counts.invalidated, counts.refused_style, counts.live),
        (refused, 0, live),
        "{case}: counts\n{FIX}"
    );
    for (row, &root) in roots.iter().enumerate().take(refused) {
        assert_eq!(
            ours.children(root),
            vec![members[row]],
            "{case}: row {row} keeps its member's id\n{FIX}"
        );
    }
    assert_eq!(
        ours.arena.reserved(),
        live,
        "{case}: reserved ids left\n{FIX}"
    );
    assert_eq!(scene(&ours), scene(&theirs), "{case}: scene\n{FIX}");
    written_after(&mut ours, members[0], trigger);
}

/// A write to an invalidated row's member updates its node, with no
/// second materialise.
fn written_after(ours: &mut Document, member: NodeId, trigger: &Trigger) {
    let case = trigger.case;
    ours.set_attribute(member, "data-n", "1");
    ours.update(trigger.after).expect("the write's update");
    assert_eq!(ours.attribute(member, "data-n"), Some("1"), "{case}\n{FIX}");
    assert_eq!(
        ours.compact_counts().materialised_by_mutation,
        0,
        "{case}: already ordinary\n{FIX}"
    );
}
