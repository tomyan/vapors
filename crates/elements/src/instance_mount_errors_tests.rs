//! A compact row's public errors (N1 S2, §3.1, T5b): a member's shape
//! refusal and a sheet's keyed refusal are kept per member and reported
//! after the root's own, so each update's errors equal selection off's,
//! in value, order and count, while compact and after a materialise; and
//! a compact root never takes the tree check's cached answer for its key.

use vapors_dom::Dom;
use vapors_dom::instance::Template;

use crate::document::Document;

use super::mount_page::{
    COMPILED_ROW, FIX, ROWS, SHAPE_REFUSED_ROW, document, errors, member, mount, record,
};

/// What is done to a page between updates, the same on both pages.
type Step = fn(&mut Document, &[vapors_dom::NodeId]);

/// After each update, refusals the root gains later: an undeclared
/// event's listener, a class it does not list, then a member write that
/// makes the first row ordinary.
const STEPS: [(&str, Step); 4] = [
    ("mounted", |_, _| {}),
    ("root listens to an undeclared event", |doc, roots| {
        doc.listen(roots[0], "dragstart", Box::new(|_| {}));
    }),
    ("root toggles an unlisted class", |doc, roots| {
        doc.toggle_classes(roots[0], &[("unlisted", true)]);
    }),
    (
        "a member write makes the first row ordinary",
        |doc, roots| {
            let cell = member(doc, roots[0]);
            doc.toggle_classes(cell, &[("unlisted", true)]);
        },
    ),
];

#[test]
fn a_shape_refused_members_errors_equal_selection_offs_at_each_step() {
    same_errors_at_each_step(&SHAPE_REFUSED_ROW, false, "shape-refused member");
}

#[test]
fn a_sheet_added_from_rust_refuses_compact_members_as_ordinary_ones() {
    same_errors_at_each_step(&COMPILED_ROW, true, "sheet added from Rust");
}

fn same_errors_at_each_step(template: &'static Template, rust_sheet: bool, case: &str) {
    // Given
    let [mut ours, mut theirs] = [true, false].map(|selected| {
        let mut doc = document(selected);
        if rust_sheet {
            doc.add_stylesheet("added.css", ".other { color: red; }")
                .expect("parses");
        }
        let roots: Vec<_> = (0..ROWS)
            .map(|_| mount(&mut doc, template, record("")))
            .collect();
        (doc, roots)
    });
    assert_eq!(ours.0.compact_counts().live, ROWS, "{case}: compact\n{FIX}");
    for (step, act) in STEPS {
        // When
        act(&mut ours.0, &ours.1);
        act(&mut theirs.0, &theirs.1);
        let (our_errors, their_errors) = (errors(&mut ours.0), errors(&mut theirs.0));

        // Then
        assert_ne!(their_errors, "[]", "{case}, {step}: the control refuses");
        assert_eq!(our_errors, their_errors, "{case}, {step}\n{FIX}");
    }
    assert_eq!(
        ours.0.compact_counts().materialised_by_mutation,
        1,
        "{case}\n{FIX}"
    );
}

#[test]
fn a_compact_root_does_not_take_an_ordinary_roots_cached_tree_answer() {
    // Given: an ordinary row of the template checked first, caching its
    // root key's answer; then a compact row of the same template (a
    // member shape refusal the cached root answer does not hold)
    let script = |selected_later: bool| {
        let mut doc = document(false);
        let ordinary = mount(&mut doc, &SHAPE_REFUSED_ROW, record(""));
        let mut seen = vec![errors(&mut doc)];
        doc.select_compact(selected_later);
        let compact = mount(&mut doc, &SHAPE_REFUSED_ROW, record(""));
        seen.push(errors(&mut doc));

        // When: the ordinary row goes
        doc.remove(ordinary);
        seen.push(errors(&mut doc));
        seen.push(errors(&mut doc));
        (doc, compact, seen)
    };
    let (ours, compact, our_errors) = script(true);
    let (_, _, their_errors) = script(false);

    // Then: the compact root is kept as refusing, and every update's
    // errors are selection off's
    assert!(
        ours.is_node_free(compact),
        "the second row is compact\n{FIX}"
    );
    assert!(
        ours.checks.tree.contains(&compact),
        "kept as refusing\n{FIX}"
    );
    assert_eq!(our_errors, their_errors, "{FIX}");
}
