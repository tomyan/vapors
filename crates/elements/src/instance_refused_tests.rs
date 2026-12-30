//! Rows the style pass refuses (N1 S1): each clause E3 to E8 makes its
//! row ordinary in the first update, before layout, its ids kept, with
//! no mark left for the next update; a failed update leaves nothing
//! recorded; a later restyle refusing one row leaves the rest compact.

use vapors_dom::{CompiledSheet, Dom, NodeId};

use crate::document::Document;

use super::selected_page::{FIX, ROWS, page, reserved_ids, scene, unselected_scene, viewport};

/// Each clause E3 to E8 as a rule a row's styles meet.
const CLAUSES: [(&str, &str); 8] = [
    ("E3 root clips", ".row { overflow: hidden; }"),
    ("E3 root scrolls", ".row { overflow: auto; }"),
    ("E4 root rounded", ".row { border-radius: 4px; }"),
    ("E5 stacking member", ".cell { z-index: 1; }"),
    (
        "E5 auto layer under a static root",
        ".row { position: static; }",
    ),
    ("E5 member clips", ".cell { overflow: hidden; }"),
    (
        "E7 inline member",
        ".cell { position: static; display: inline; }",
    ),
    (
        "E8 member hover rule",
        ".cell:hover { background-color: rgb(9 9 9); }",
    ),
];

/// The sheets each clause is met under: plain, one with an `:empty`
/// rule (the materialised root's own restyle), one with a `:has()` rule
/// (an ancestor's restyle for the new children).
const SHEETS: [(&str, &str); 3] = [
    ("plain", ""),
    (":empty", ".row:empty { color: rgb(4 5 6); }"),
    (":has()", "body:has(.cell) { color: rgb(7 8 9); }"),
];

#[test]
fn a_row_each_clause_refuses_is_made_ordinary_in_its_first_update() {
    for (clause, rule) in CLAUSES {
        for (sheet, extra) in SHEETS {
            let css = format!("{rule} {extra}");
            refused_in_first_update(&css, &format!("{clause} under the {sheet} sheet"));
        }
    }
}

fn refused_in_first_update(css: &str, case: &str) {
    // Given: a selected page whose rows the rule refuses
    let (mut doc, roots) = page(css, true);
    let members: Vec<NodeId> = roots
        .iter()
        .map(|&root| reserved_ids(&doc, root)[0])
        .collect();

    // When
    doc.update(viewport())
        .unwrap_or_else(|errors| panic!("{case}: {errors:?}\n{FIX}"));

    // Then: every row ordinary, its ids kept, none reserved, painted as
    // with selection off
    let counts = doc.compact_counts();
    assert_eq!(
        (counts.refused_style, counts.live),
        (ROWS, 0),
        "{case}\n{FIX}"
    );
    assert_eq!(doc.arena.reserved(), 0, "{case}: reserved ids\n{FIX}");
    for (&root, &member) in roots.iter().zip(&members) {
        assert_eq!(doc.children(root), vec![member], "{case}: ids kept\n{FIX}");
    }
    assert_eq!(scene(&doc), unselected_scene(css), "{case}\n{FIX}");
    // and the next update is quiet: no mark leaked from the round
    doc.update(viewport()).expect("the page updates again");
    assert_eq!(
        doc.update_counts().elements_restyled,
        0,
        "{case}: leaked marks\n{FIX}"
    );
}

#[test]
fn a_failed_update_leaves_no_refused_root_and_no_row_made_ordinary_twice() {
    // Given: rows E4 refuses, and unrelated right-to-left text, which
    // the tree check refuses (no stylesheet input fails the restyle
    // itself)
    let (mut doc, _) = page(".row { border-radius: 4px; }", true);
    let body = doc.body();
    let refusing = doc.create_text("\u{5e9}\u{5dc}\u{5d5}\u{5dd}");
    doc.insert_before(body, refusing, None);

    // When: the update fails
    assert!(
        doc.update(viewport()).is_err(),
        "the text fails the update\n{FIX}"
    );

    // Then: nothing recorded is left, and once the text goes each row
    // has been made ordinary once
    assert!(
        doc.instances.compact.refused_roots.is_empty(),
        "refused roots left\n{FIX}"
    );
    doc.remove(refusing);
    doc.update(viewport()).expect("the fixed page updates");
    let counts = doc.compact_counts();
    assert_eq!((counts.refused_style, counts.live), (ROWS, 0), "{FIX}");
}

#[test]
fn a_restyle_that_refuses_one_row_keeps_the_others_calcs_and_checks() {
    // Given: rows whose cells hold a calc, updated; a body class that
    // restyles every row to an equal value and refuses the first (T4c:
    // debug builds' `assert_calcs_kept` runs in this update)
    let css = ".cell { width: calc(4px + 6px); }";
    let (mut doc, roots) = page(css, true);
    add_body_class_rules(&mut doc);
    doc.update(viewport()).expect("the page updates");
    let body = doc.body();

    // When
    doc.set_attribute(body, "class", "t");
    doc.update(viewport()).expect("the restyled page updates");

    // Then: the first row ordinary, the rest compact, painted as with
    // selection off
    let counts = doc.compact_counts();
    assert_eq!((counts.refused_style, counts.live), (1, ROWS - 1), "{FIX}");
    assert!(!doc.is_node_free(roots[0]), "the refused row\n{FIX}");
    let (mut off, _) = page(css, false);
    add_body_class_rules(&mut off);
    off.update(viewport()).expect("the unselected page updates");
    let off_body = off.body();
    off.set_attribute(off_body, "class", "t");
    off.update(viewport())
        .expect("the unselected page updates again");
    assert_eq!(scene(&doc), scene(&off), "{FIX}");
}

/// T4c's rules on the body's class, in a global sheet: a scoped sheet
/// does not reach the body, which is outside its scope.
fn add_body_class_rules(doc: &mut Document) {
    let rules = ".t .row { height: 20px; } .t .row:first-child { overflow: hidden; }";
    doc.add_global_style(CompiledSheet::for_tests("instance_selected_t4c", rules));
}
