//! Node-free rows that may take kept styles (`instance_restyle_share.rs`)
//! refuse what a fresh page of the refused row alone refuses: a `:has()`
//! that finds an element through a sibling's toggle, which the element's
//! own inputs do not hold, and a later element's out-of-domain binding
//! after an earlier element took kept styles. Each refusal is held on the
//! debug path, which styles a hit one by one as well (`check_member`),
//! and on the release path, which does not (`verify_as_release`).

use vapors_dom::BoundValue;
use vapors_dom::instance::{Record, RecordBuilder};

use super::shared_page::{Member, refusals, rows, template};
use crate::document::Document;

const FIX: &str = "see crates/elements/src/instance_restyle_share.rs (decide_template, check_member); reproduce: cargo nextest run -p vapors-elements --features e712-diag shared_refusal_tests";

const BOXES: &str = ".row { position: relative; height: 20px; } \
    .a { width: 10px; height: 10px; } \
    .cell { width: 10px; height: 10px; background-color: rgb(1 2 3); } \
    .fill { height: 6px; }";

/// `.a`, whose toggle sets `on`, and `.cell` after it.
const SIBLINGS: [Member; 2] = [
    Member {
        class: "a",
        toggle: Some("on"),
        width: false,
    },
    Member {
        class: "cell",
        toggle: None,
        width: false,
    },
];

/// `.a`, which holds no slot, and `.fill` after it, binding its width.
const FILLED: [Member; 2] = [
    Member {
        class: "a",
        toggle: None,
        width: false,
    },
    Member {
        class: "fill",
        toggle: None,
        width: true,
    },
];

/// A global rule whose subject is outside the template, so no template
/// key takes it as a candidate and every key still shares, but whose
/// `:has()` finds `.cell` when `.a` before it is on.
const HAS: &str = "body:has(.a.on + .cell) { color: red; }";

/// What a `:has()` that finds a template element is refused as
/// (`style/instance_risks.rs` `refused`).
const RISK: &str = "or finds it by :has(), which a template element cannot answer";

fn toggled(on: bool) -> Record {
    RecordBuilder::new(0, 0).toggle(on).finish()
}

fn width(px: f32) -> Record {
    RecordBuilder::new(0, 1)
        .bound(BoundValue::Length(px))
        .finish()
}

/// The (styled one by one, given kept styles) counts of one update of
/// `records`' rows, which must update.
fn taken(global: &'static str, members: &[Member], records: &[Record]) -> (usize, usize) {
    let (mut doc, _) = rows(template(BOXES, members), (BOXES, global), records);
    // the counters are the thread's: drop what an earlier page left
    let _ = Document::e712_template_styles_taken();
    let refused = refusals(&mut doc);
    assert!(refused.is_empty(), "refused: {refused:?}\n{FIX}");
    Document::e712_template_styles_taken()
}

/// What one update of `records`' rows refuses, on the release path when
/// `release`, held equal to what a fresh page of the last record's row
/// alone refuses; and that update's (styled one by one, given kept
/// styles) counts.
fn refused_as_fresh(
    release: bool,
    (global, members): (&'static str, &[Member]),
    records: &[Record],
) -> (Vec<String>, (usize, usize)) {
    let template = template(BOXES, members);
    let last = std::slice::from_ref(records.last().expect("a record"));
    let (mut fresh, _) = rows(template, (BOXES, global), last);
    let (mut doc, _) = rows(template, (BOXES, global), records);
    if release {
        fresh.verify_as_release();
        doc.verify_as_release();
    }
    let _ = Document::e712_template_styles_taken();
    let refused = refusals(&mut doc);
    let taken = Document::e712_template_styles_taken();
    let expected = refusals(&mut fresh);
    assert_eq!(refused, expected, "release path: {release}\n{FIX}");
    (refused, taken)
}

/// Given an earlier row's `.cell` styled with `.a` off, whose inputs a
/// later row's `.cell` matches with `.a` on; when they update; then the
/// later row is refused for the `:has()` rule, as on a fresh page.
fn sibling_toggle_refused(release: bool) {
    let records = [toggled(false), toggled(true)];
    let (refused, _) = refused_as_fresh(release, (HAS, &SIBLINGS), &records);
    let named = |why: &String| why.contains(RISK) && why.contains("`body:has(.a.on + .cell)`");
    assert!(
        refused.iter().any(named),
        "release path: {release}; refused as {refused:?}\n{FIX}"
    );
}

/// Given a second row whose `.a` has the first row's inputs and whose
/// `.fill` binds a negative width; when they update; then the second row
/// is refused for the width, as on a fresh page, after its `.a` took kept
/// styles: `taken` counts the update.
fn width_refused_after_a_hit(release: bool, taken: (usize, usize)) {
    let records = [width(5.0), width(-3.0)];
    let (refused, counted) = refused_as_fresh(release, ("", &FILLED), &records);
    assert!(
        refused.iter().any(|why| why.contains("outside its domain")),
        "release path: {release}; refused as {refused:?}\n{FIX}"
    );
    assert_eq!(counted, taken, "release path: {release}\n{FIX}");
}

#[test]
fn rows_of_equal_inputs_take_kept_styles_under_rules_no_risk_holds() {
    // Given: three rows of `.a` off, and two of the same width
    let off = [toggled(false), toggled(false), toggled(false)];
    let filled = [width(5.0), width(5.0)];

    // When / Then: each template styles its two elements once
    assert_eq!(taken("", &SIBLINGS, &off), (2, 4), "{FIX}");
    assert_eq!(taken("", &FILLED, &filled), (2, 2), "{FIX}");
}

#[test]
fn a_has_rule_reaching_an_element_through_a_sibling_toggle_keeps_its_template_from_kept_styles() {
    // Given: rows of equal inputs, under a `:has()` that could find `.cell`
    let off = [toggled(false), toggled(false)];

    // When / Then: every element is styled one by one
    assert_eq!(taken(HAS, &SIBLINGS, &off), (4, 0), "{FIX}");
}

#[test]
fn a_row_whose_sibling_toggle_lets_a_has_rule_find_an_element_is_refused_as_on_a_fresh_page() {
    sibling_toggle_refused(false);
}

#[test]
fn on_the_release_path_a_row_whose_sibling_toggle_lets_a_has_rule_find_an_element_is_refused_as_on_a_fresh_page()
 {
    sibling_toggle_refused(true);
}

/// The debug path counts no hit that refuses: `check_member` refuses the
/// second row's `.a` before it is counted, so only the first row's two
/// elements are; that the hit was taken is pinned by breaking
/// `check_member` (the commit names the run).
#[test]
fn a_later_elements_out_of_domain_width_after_an_earlier_element_took_kept_styles_is_refused_as_on_a_fresh_page()
 {
    width_refused_after_a_hit(false, (2, 0));
}

/// The second row's `.a` is given kept styles; its `.fill` is styled one
/// by one, and refused.
#[test]
fn on_the_release_path_a_later_elements_out_of_domain_width_after_an_earlier_element_took_kept_styles_is_refused_as_on_a_fresh_page()
 {
    width_refused_after_a_hit(true, (3, 1));
}
