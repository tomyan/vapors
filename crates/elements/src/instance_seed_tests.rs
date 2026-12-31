//! A row made ordinary by a mutation takes its members' computed and
//! used styles from its instance (`instance_seed.rs`): the update after
//! restyles what the same write restyles with selection off, and paints
//! the same. The rows the seed falls back for restyle as before.

use vapors_dom::Dom;

use super::page::{FIX, Outcome, ROWS, document, members, mount_detached, outcome, page, seeded};

type Write = fn(&mut crate::document::Document, &[vapors_dom::NodeId]);

/// `css`'s page with selection on and off, updated, then `write` on
/// each, given the first row's root and members, and updated again;
/// both outcomes and the selected page's seeded rows.
fn written(css: &str, write: Write) -> (Outcome, Outcome, usize) {
    let [ours, theirs] = [true, false].map(|selected| {
        let (mut doc, roots) = page(css, selected);
        doc.update(super::page::viewport())
            .expect("the page updates");
        let mut named = vec![roots[0]];
        named.extend(members(&doc, roots[0]));
        write(&mut doc, &named);
        let outcome = outcome(&mut doc);
        (outcome, seeded(&doc))
    });
    (ours.0, theirs.0, ours.1)
}

/// Writes a longer text into the first row's first cell.
fn rename(doc: &mut crate::document::Document, named: &[vapors_dom::NodeId]) {
    doc.set_text(named[2], "a much longer name");
}

#[test]
fn a_text_written_into_a_compact_row_restyles_no_element() {
    // Given, When
    let (ours, theirs, seeded) = written("", rename);

    // Then
    assert_eq!(seeded, 1, "the row is seeded\n{FIX}");
    assert_eq!(ours, theirs, "{FIX}");
    assert_eq!(ours.2, 0, "no element restyled\n{FIX}");
}

#[test]
fn an_attribute_a_sibling_rule_reads_restyles_as_with_selection_off() {
    // Given: the second cell styled by the first's attribute and by its place
    let css = ".cell[data-x] + .cell { background-color: rgb(9 9 9); } \
        .cell:nth-child(2) { height: 12px; }";

    // When
    let (ours, theirs, seeded) =
        written(css, |doc, named| doc.set_attribute(named[1], "data-x", "1"));

    // Then
    assert_eq!(seeded, 1, "the row is seeded\n{FIX}");
    assert_eq!(ours, theirs, "{FIX}");
}

#[test]
fn a_sibling_rule_reading_a_toggled_class_restyles_nothing_and_paints_as_with_selection_off() {
    // Given: the second cell styled by the first cell's toggled class,
    // the first by it too
    let css = ".cell.on + .cell { background-color: rgb(9 9 9); } .cell.on { height: 14px; }";

    // When
    let (ours, theirs, seeded) = written(css, rename);

    // Then: the bound and toggled texts written unmarked, the styles the
    // record's
    assert_eq!(seeded, 1, "the row is seeded\n{FIX}");
    assert_eq!(ours, theirs, "{FIX}");
    assert_eq!(ours.2, 0, "no element restyled\n{FIX}");
}

#[test]
fn a_root_attribute_making_seeded_members_inline_lays_out_as_with_selection_off() {
    // Given: a rule the root's attribute turns on, making the cells
    // inline with padding (E7 keeps such members from mounting compact)
    let css = ".row[data-in] .cell { display: inline; padding-top: 4px; }";

    // When: a text write seeds the row, then the root takes the attribute
    let (ours, theirs, seeded) = written(css, |doc, named| {
        rename(doc, named);
        doc.set_attribute(named[0], "data-in", "1");
    });

    // Then: the seeded members restyled from the root's mark, with the
    // errors and scene selection off gives
    assert_eq!(seeded, 1, "the row is seeded\n{FIX}");
    assert_eq!((ours.0, ours.1), (theirs.0, theirs.1), "{FIX}");
}

#[test]
fn a_root_restyled_in_the_same_update_restyles_its_seeded_members() {
    // Given: a rule on the cells the root's attribute turns on
    let css = ".row[data-on] .cell { background-color: rgb(200 0 0); }";

    // When: the root's attribute, then a text write that seeds the row
    let (ours, theirs, seeded) = written(css, |doc, named| {
        doc.set_attribute(named[0], "data-on", "1");
        rename(doc, named);
    });

    // Then
    assert_eq!(seeded, 1, "the row is seeded\n{FIX}");
    assert_eq!(ours, theirs, "{FIX}");
}

#[test]
fn a_seeded_member_with_a_calc_width_relays_out_when_its_font_size_changes() {
    // Given
    // (a percentage, which would keep the calc to layout, fails the
    // compact row's first update before any seed: a defect of its own)
    let css = ".cell { width: calc(10px + 1em); }";

    // When: seeded, updated, then the root's font size changed
    let (ours, theirs, seeded) = written(css, |doc, named| {
        rename(doc, named);
        doc.update(super::page::viewport())
            .expect("the seeded update");
        doc.set_attribute(named[0], "style", "font-size: 30px");
    });

    // Then
    assert_eq!(seeded, 1, "the row is seeded\n{FIX}");
    assert_eq!(ours, theirs, "{FIX}");
}

#[test]
fn a_write_to_a_seeded_members_template_set_style_is_refused_as_with_selection_off() {
    // Given, When: the text write seeds the row, then the second cell's
    // `style`, which its template sets, written directly
    let (ours, theirs, seeded) = written("", |doc, named| {
        rename(doc, named);
        doc.set_attribute(named[3], "style", "display: inline; padding-top: 4px");
    });

    // Then
    assert_eq!(seeded, 1, "the row is seeded\n{FIX}");
    assert!(
        ours.0.contains("is set from its template"),
        "{}\n{FIX}",
        ours.0
    );
    assert_eq!(ours, theirs, "{FIX}");
}

#[test]
fn a_row_under_has_or_empty_rules_is_not_seeded() {
    for css in [
        ".row:has(.zz) { height: 30px; }",
        ".cell:empty { height: 12px; }",
    ] {
        // Given, When
        let (ours, theirs, seeded) = written(css, rename);

        // Then
        // (not the elements restyled: the fallback restyles the row's
        // members, as every materialise did before the seed)
        assert_eq!(seeded, 0, "{css}: not seeded\n{FIX}");
        assert_eq!((ours.0, ours.1), (theirs.0, theirs.1), "{css}\n{FIX}");
    }
}

#[test]
fn a_detached_row_written_to_is_not_seeded() {
    let [ours, theirs] = [true, false].map(|selected| {
        // Given: a styled page, and a row mounted and not inserted
        let (mut doc, _) = page("", selected);
        doc.update(super::page::viewport())
            .expect("the page updates");
        let root = mount_detached(&mut doc, "detached");

        // When: its text written while detached, then inserted
        let text = members(&doc, root)[1];
        doc.set_text(text, "a much longer name");
        let body = doc.body();
        doc.append(body, root);
        (outcome(&mut doc), seeded(&doc))
    });

    // Then
    assert_eq!(ours.1, 0, "not seeded\n{FIX}");
    assert_eq!((ours.0.0, ours.0.1), (theirs.0.0, theirs.0.1), "{FIX}");
}

#[test]
fn a_styled_row_moved_out_of_the_document_and_written_to_is_not_seeded() {
    let [ours, theirs] = [true, false].map(|selected| {
        // Given: a styled page, its first row then moved under a detached
        // element, compact and styled still
        let (mut doc, roots) = page("", selected);
        doc.update(super::page::viewport())
            .expect("the page updates");
        let holder = doc.create_element("div");
        doc.append(holder, roots[0]);

        // When: its text written while out, then the holder inserted
        let text = members(&doc, roots[0])[1];
        doc.set_text(text, "a much longer name");
        let body = doc.body();
        doc.append(body, holder);
        (outcome(&mut doc), seeded(&doc))
    });

    // Then
    assert_eq!(ours.1, 0, "not seeded\n{FIX}");
    assert_eq!((ours.0.0, ours.0.1), (theirs.0.0, theirs.0.1), "{FIX}");
}

#[test]
fn a_row_written_to_before_its_first_restyle_is_not_seeded() {
    let [ours, theirs] = [true, false].map(|selected| {
        // Given: a styled page, then a row inserted and not yet restyled
        let (mut doc, _) = page("", selected);
        doc.update(super::page::viewport())
            .expect("the page updates");
        let root = mount_detached(&mut doc, "late");
        let body = doc.body();
        doc.append(body, root);

        // When
        let text = members(&doc, root)[1];
        doc.set_text(text, "a much longer name");
        (outcome(&mut doc), seeded(&doc))
    });

    // Then
    assert_eq!(ours.1, 0, "not seeded\n{FIX}");
    assert_eq!((ours.0.0, ours.0.1), (theirs.0.0, theirs.0.1), "{FIX}");
}

#[test]
fn a_seeded_row_removed_before_the_next_update_leaves_nothing_for_the_node_in_its_slot() {
    let [ours, theirs] = [true, false].map(|selected| {
        // Given: a styled page whose first row is seeded by a write
        let (mut doc, roots) = page("", selected);
        doc.update(super::page::viewport())
            .expect("the page updates");
        let text = members(&doc, roots[0])[1];
        doc.set_text(text, "a much longer name");

        // When: the row removed, and rows mounted into the freed slots
        doc.remove(roots[0]);
        let body = doc.body();
        for row in 0..ROWS {
            let root = mount_detached(&mut doc, &format!("again {row}"));
            doc.append(body, root);
        }
        (outcome(&mut doc), seeded(&doc))
    });

    // Then
    // (not the elements restyled: the new rows mount compact, and their
    // members are no elements to restyle)
    assert_eq!(ours.1, 1, "the removed row was seeded\n{FIX}");
    assert_eq!((ours.0.0, ours.0.1), (theirs.0.0, theirs.0.1), "{FIX}");
}

// debug builds only: the fresh restyle it relies on runs only there
#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "differs from a fresh one")]
fn a_wrong_seed_is_caught_by_the_debug_builds_fresh_restyle() {
    // Given: a styled page, the seed made to give a member another style
    let (mut doc, roots) = page(".row { color: rgb(0 0 200); }", true);
    doc.update(super::page::viewport())
        .expect("the page updates");
    doc.instances.compact.forge_seed = true;

    // When: a write seeds the first row, and the page updates
    let text = members(&doc, roots[0])[1];
    doc.set_text(text, "a much longer name");
    let _ = doc.update(super::page::viewport());

    // Then: the fresh restyle the seed's update runs panics
}

#[test]
fn a_seed_page_document_starts_with_no_row_seeded() {
    // Given, When
    let doc = document("", true);

    // Then
    assert_eq!(seeded(&doc), 0, "{FIX}");
}
