//! The baseline row of WPT css/css-flexbox/align-items-baseline-row-horz.html
//! (WPT f728144432fdfe36a80fe9b7534f5eeab9e65298), reduced to what the
//! compiler's baseline-row hint accepts, in three states: original, its
//! first item edited to text too wide to fit, and restored. Each state is
//! compared to an unhinted fresh document, to Chromium's boxes
//! (`baseline_row_wpt_chromium.rs`), and for whether the row was reused.
//!
//! The headless frame lays out at whole pixels, so Chromium's steps are
//! whole widths; the widths one f32 step either side of the exact fit are
//! compared to the fresh document only. The reduction below is as far as
//! the hint's two plain text labels allow. Every document here has lanes
//! off (`lane_page::page`), and the row sits at the body's origin, so its
//! boxes' parent-relative places are Chromium's viewport ones.
//!
//! Kept from the WPT page: a flex row with `align-items: baseline` and a
//! fixed block size whose first two items are text at 30px and 20px with
//! `line-height: 1`. Left out: the third, vertical-writing-mode item, the
//! items' margins, the row's border and `inline-size: min-content`, the
//! `<br>` second lines, and Ahem (the bundled Geist is used). Its
//! `data-offset-y` assertions (32, 40, 16) do not apply to the reduction.
use super::chromium::{CSS, STEPS};
use super::tests::{boxes, final_answer, resize};
use crate::Document;
use crate::layout::lane_page::{element, page};
use vapors_dom::{Dom, NodeId, StyleKey, Winners};

static TARGET: StyleKey = StyleKey {
    site: "align-items-baseline-row-horz.wisp:1:1",
    scope: None,
    tag: "div",
    classes: &["target"],
    toggles: &[],
    style: None,
    attributes: &[],
    bound: &[],
    winners: Winners::Unanalysed,
};
const SHORT: &str = "line1";
const LONG: &str = "line1 line1 line1 line1 line1";
/// Chromium's geometry tolerance: its layout unit, 1/64 CSS px.
const TOLERANCE: f32 = 1. / 64.;

fn row(hint: bool, first: &str) -> (Document, NodeId) {
    let mut target = None;
    let doc = page(CSS, |doc, root| {
        let row = if hint {
            doc.create_baseline_text_row(&TARGET)
        } else {
            doc.create_keyed_element(&TARGET)
        };
        doc.append(root, row);
        element(doc, row, "first", Some(first));
        element(doc, row, "second", Some("line2"));
        target = Some(row);
    });
    (doc, target.unwrap())
}

fn set_first(doc: &mut Document, row: NodeId, text: &str) {
    let first = doc.children(row)[0];
    let node = doc.children(first)[0];
    if doc.text(node) != Some(text) {
        doc.set_text(node, text);
    }
}

/// `LayoutBox::baseline_row_reused`: some answer in the row's cache came
/// from reuse. It stays set through later Taffy passes until the cache is
/// cleared: `settle` reads it to know that a cached answer skipped the
/// labels' layout, so an edit under the row must check the labels still
/// fit before keeping the cache. The edits here change a label's width,
/// so they clear it; an edit that keeps the width can keep the cache and
/// the flag. It does not say whether the last update reused the row;
/// `Pair::step` answers that.
fn flagged(doc: &Document, row: NodeId) -> bool {
    let slot = doc.boxes.slot_of(row).unwrap();
    doc.boxes.placed.boxes[slot].baseline_row_reused
}

/// A hinted row and an unhinted twin given the same edits and widths.
struct Pair {
    hinted: (Document, NodeId),
    twin: (Document, NodeId),
}

impl Pair {
    fn new() -> Self {
        Self {
            hinted: row(true, SHORT),
            twin: row(false, SHORT),
        }
    }

    /// Sets the first item's text and the width in both, and answers
    /// whether this update reused the row: Taffy laid out fewer boxes in
    /// the whole hinted document than in the twin. A reuse skips the
    /// row and its items (2 boxes against 5 or more here). The count is
    /// the document's, not the row's: on some Taffy passes the hinted
    /// document lays out more than the twin, and a change that added
    /// layouts elsewhere could hide a reuse.
    fn step(&mut self, text: &str, width: f32) -> bool {
        for (doc, target) in [&mut self.hinted, &mut self.twin] {
            set_first(doc, *target, text);
            resize(doc, width);
        }
        assert!(!flagged(&self.twin.0, self.twin.1), "the twin is unhinted");
        let laid = |doc: &Document| doc.update_counts().boxes_laid_out;
        laid(&self.hinted.0) < laid(&self.twin.0)
    }
}

/// The hinted row's boxes are an unhinted fresh document's, built with
/// `text` and resized once to `width`.
fn assert_fresh(doc: &Document, target: NodeId, text: &str, width: f32, step: &str) {
    let (mut fresh, reference) = row(false, text);
    resize(&mut fresh, width);
    assert_eq!(boxes(doc, target), boxes(&fresh, reference), "{step}");
    assert_eq!(
        final_answer(doc, target),
        final_answer(&fresh, reference),
        "{step}: baseline and overflow"
    );
}

/// The row's, first item's and second item's `[x, y, width, height]`
/// are Chromium's within 1/64 px.
fn assert_chromium(doc: &Document, target: NodeId, expected: &[[f32; 4]; 3], step: &str) {
    let laid = boxes(doc, target);
    for (index, wanted) in expected.iter().enumerate() {
        let (at, size) = (laid[index].location, laid[index].size);
        let ours = [at.x, at.y, size.width, size.height];
        for (ours, wanted) in ours.iter().zip(wanted) {
            assert!(
                (ours - wanted).abs() <= TOLERANCE,
                "{step}: box {index} is {ours:?}, Chromium's {wanted:?}"
            );
        }
    }
}

/// Whether each of `STEPS` reuses the row: on a resize after a layout
/// that proved both items fit (the edited text fits at 520, so 519
/// reuses), and not at a width too narrow for them (100, and 300, 299
/// and 200 edited), or on the first layout after either or after an
/// edit, which Taffy runs to prove the fit again. Step 0 changes
/// nothing, so nothing is laid out.
const REUSED: [bool; 16] = [
    false, true, true, false, false, true, // original
    false, false, false, false, true, false, // edited
    false, true, false, false, // restored
];
/// `flagged` after each step: set by the first reuse, kept through the
/// Taffy passes that follow, cleared by both of these edits.
const FLAGGED: [bool; 16] = [
    false, true, true, true, true, true, // original
    false, false, false, false, true, true, // edited
    false, true, true, true, // restored
];

#[test]
fn the_wpt_baseline_row_is_chromiums_and_a_fresh_documents_through_an_edit_and_its_restore() {
    // Given
    let mut pair = Pair::new();
    for (index, (text, width, chromium)) in STEPS.iter().enumerate() {
        let step = format!("step {index}: {text:?} at {width}");
        // When
        let reused = pair.step(text, *width);
        // Then
        let (doc, target) = (&pair.hinted.0, pair.hinted.1);
        assert_eq!(reused, REUSED[index], "{step}: reused in this update");
        assert_eq!(flagged(doc, target), FLAGGED[index], "{step}: flag");
        assert_fresh(doc, target, text, *width, &step);
        assert_chromium(doc, target, chromium, &step);
    }
}

#[test]
fn the_steps_hold_all_three_states_in_order() {
    // Given
    let texts: Vec<&str> = STEPS.iter().map(|step| step.0).collect();
    let mut states = texts.clone();
    // When
    states.dedup();
    // Then: an edited state between two original ones
    assert_eq!(states, [SHORT, LONG, SHORT]);
    assert_eq!((texts.len(), texts.len()), (REUSED.len(), FLAGGED.len()));
}

/// The widths around the exact fit, down through it and back up, and
/// whether the row is reused at each. The proof asks for strictly more
/// than the fit rounded up one f32 step, so one step above the fit goes
/// through Taffy and two steps above is the narrowest reuse. Coming
/// back up, the first width that fits is laid out by Taffy to prove it.
fn around(fit: f32) -> [(f32, bool); 9] {
    let above = fit.next_up();
    let wide = above.next_up();
    [
        (300., true),
        (wide, true),
        (above, false),
        (fit, false),
        (fit.next_down(), false),
        (fit, false),
        (above, false),
        (wide, false),
        (300., true),
    ]
}

/// From a row laid out at 300 by Taffy: a resize to 299, then `around`.
fn assert_exact_fit_steps(pair: &mut Pair, state: &str) {
    let laid = boxes(&pair.hinted.0, pair.hinted.1);
    let fit = laid[2].location.x + laid[2].size.width;
    assert!(pair.step(SHORT, 299.), "{state}: reused at 299");
    for (index, (width, expect_reuse)) in around(fit).into_iter().enumerate() {
        let step = format!("{state} step {index}: width {width} around fit {fit}");
        // When
        let reused = pair.step(SHORT, width);
        // Then
        assert_eq!(reused, expect_reuse, "{step}: reused in this update");
        assert_fresh(&pair.hinted.0, pair.hinted.1, SHORT, width, &step);
    }
}

#[test]
fn the_row_crosses_its_exact_fit_in_both_directions_before_and_after_the_edit() {
    // Given: a row that has crossed its fit and come back
    let mut pair = Pair::new();
    assert_exact_fit_steps(&mut pair, "original");
    // When: edited to text that wraps, then restored
    assert!(!pair.step(LONG, 300.), "the edited row is not reused");
    assert_fresh(&pair.hinted.0, pair.hinted.1, LONG, 300., "edited");
    assert!(!pair.step(SHORT, 300.), "Taffy proves the restored fit");
    // Then
    assert_exact_fit_steps(&mut pair, "restored");
}
