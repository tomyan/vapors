//! Work an update owes with no change noted (`update_quiet.rs`
//! `owes_work`): each kind makes the next update not quiet. A debug
//! build's check of a quiet update fails on a change made without a note.

use vapors_dom::Dom;

use super::tests::{Input, VIEWPORT, page};

/// Each kind of owed work, made without a note: a write the update
/// reads; most are set as the update leaves them, `listen` and
/// `declare_events` are the writes that make them.
fn owed() -> Vec<Input> {
    vec![
        ("every node to check, by a new event declared", |doc, _| {
            doc.declare_events(&["owed"]);
        }),
        ("a node to check, by a listener added", |doc, row| {
            doc.listen(row, "click", Box::new(|_| {}));
        }),
        ("every box marked", |doc, _| {
            doc.boxes.marks.all = true;
        }),
        ("a box marked", |doc, row| doc.boxes.marks.mark(row)),
        ("a node's children marked", |doc, row| {
            doc.boxes.marks.mark_children(row);
        }),
        (
            "an element to restyle, as a refused appearance sink leaves it",
            |doc, row| {
                doc.dirty.element(row);
            },
        ),
        ("a subtree to restyle", |doc, row| doc.dirty.subtree(row)),
        ("every element to restyle", |doc, _| doc.dirty.everything()),
    ]
}

#[test]
fn each_kind_of_work_owed_with_nothing_noted_makes_the_next_update_not_quiet() {
    for (input, owe) in owed() {
        // Given
        let (mut doc, row) = page();

        // When
        owe(&mut doc, row);

        // Then
        assert!(!doc.changed_since_update(), "{input}: nothing noted");
        assert_eq!(doc.quiet(VIEWPORT), None, "{input}");
    }
}

#[test]
fn a_page_showing_nothing_is_never_quiet() {
    // Given: html hidden, so no box is kept and every update builds
    // and paints afresh
    let (mut doc, _) = page();
    doc.add_stylesheet("h.css", "html { display: none; }")
        .expect("parses");
    doc.update(VIEWPORT).expect("updates");

    // When / Then
    assert!(!doc.changed_since_update());
    assert_eq!(doc.quiet(VIEWPORT), None);
}

#[test]
#[should_panic(expected = "an update with nothing noted since the last did work")]
fn a_debug_build_catches_a_change_made_without_a_note() {
    // Given: the thumbs' opacity, which paint reads, changed with no
    // note, as a setter that forgot `note_change` would
    let (mut doc, _) = page();
    doc.thumb_alpha = 0;

    // When / Then: the update paints again
    let _ = doc.update(VIEWPORT);
}
