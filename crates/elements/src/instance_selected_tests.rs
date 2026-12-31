//! Production selection of compact rows, in the default build:
//! with the `pub(crate)` switch on, template rows mount compact and
//! paint as the page with selection off paints; a mutation makes one
//! row ordinary; a row is judged only by its displayed members, and
//! only once styled.

use vapors_dom::Dom;

use super::selected_page::{FIX, ROWS, page, reserved_ids, scene, unselected_scene, viewport};

#[test]
fn selected_eligible_rows_mount_compact_and_paint_as_with_selection_off() {
    // Given, When: a page of plain rows with selection on, updated
    let (mut doc, _) = page("", true);
    doc.update(viewport()).expect("the page updates");

    // Then: every row compact, and the scene selection off paints
    let counts = doc.compact_counts();
    assert_eq!(
        (counts.mounted, counts.live, counts.refused_style),
        (ROWS, ROWS, 0),
        "{FIX}"
    );
    assert_eq!(scene(&doc), unselected_scene(""), "{FIX}");
}

#[test]
fn a_mutation_of_a_selected_rows_member_materialises_that_row_alone() {
    // Given: a selected page, updated
    let (mut doc, roots) = page("", true);
    doc.update(viewport()).expect("the page updates");
    let member = reserved_ids(&doc, roots[1])[0];

    // When: a mutation names one row's member
    doc.set_attribute(member, "data-n", "1");
    doc.update(viewport()).expect("the page updates again");

    // Then: that row is ordinary with its id kept, its peers compact
    let counts = doc.compact_counts();
    assert_eq!(
        (counts.materialised_by_mutation, counts.live),
        (1, ROWS - 1),
        "{FIX}"
    );
    assert_eq!(
        doc.children(roots[1]),
        vec![member],
        "the member keeps its id\n{FIX}"
    );
    assert_eq!(doc.attribute(member, "data-n"), Some("1"), "{FIX}");
}

#[test]
fn a_hidden_member_that_clips_leaves_its_row_compact() {
    // Given, When: the only clipping member is not displayed, and a member
    // not displayed is not judged
    let css = ".cell { display: none; overflow: hidden; }";
    let (mut doc, _) = page(css, true);
    doc.update(viewport()).expect("the page updates");

    // Then
    assert_eq!(doc.compact_counts().live, ROWS, "{FIX}");
    assert_eq!(scene(&doc), unselected_scene(css), "{FIX}");
}

#[test]
fn a_row_hidden_then_shown_stays_compact_and_paints_once_shown() {
    // Given: rows under a body class that hides them, updated
    let css = ".off .row { display: none; }";
    let (mut doc, _) = page(css, true);
    let body = doc.body();
    doc.set_attribute(body, "class", "off");
    doc.update(viewport()).expect("the hidden page updates");
    assert_eq!(
        doc.compact_counts().live,
        ROWS,
        "compact while hidden\n{FIX}"
    );

    // When: shown
    doc.set_attribute(body, "class", "");
    doc.update(viewport()).expect("the shown page updates");

    // Then: judged once styled, and admitted
    let counts = doc.compact_counts();
    assert_eq!((counts.live, counts.refused_style), (ROWS, 0), "{FIX}");
    assert_eq!(scene(&doc), unselected_scene(css), "{FIX}");
}

#[test]
fn a_row_whose_member_holds_a_percentage_calc_is_refused_and_lays_out_as_with_selection_off() {
    // Given: every row's member sized by a calc() with a % term, which
    // stays a handle until layout resolves it against the containing block
    let css = ".cell { width: calc(20% + 4px); }";
    let (mut doc, _) = page(css, true);

    // When: the page updates with selection on, twice
    let first = doc.update(viewport()).map(|_| ());
    let second = doc.update(viewport()).map(|_| ());

    // Then: no row compact, each counted refused, laid out as selection
    // off lays it out
    assert_eq!((first, second), (Ok(()), Ok(())), "{FIX}");
    let counts = doc.compact_counts();
    assert_eq!((counts.live, counts.refused_style), (0, ROWS), "{FIX}");
    assert_eq!(scene(&doc), unselected_scene(css), "{FIX}");
}
