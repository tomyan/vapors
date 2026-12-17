//! Which text leaves take the layout of a leaf alike whose string
//! differs (`alike_text.rs`). Every update here is held to a fresh Taffy
//! layout by the debug build (`layout_check.rs`).

use taffy::{LayoutOutput, Size};
use vapors_dom::{Dom, NodeId};
use vapors_scene::Item;

use super::super::super::alike_text::{MEASURED, answers_alike, measured_alike};
use super::same::on_tree;
use super::{forty_more, list_of, pill};
use crate::document::Document;
use crate::layout::boxes::Content;
use crate::layout::inline::{InlineRun, InlineSpan};
use crate::layout::lane_page::element;

/// Two strings of the same glyphs in another order, which measure the
/// same: neither pair of neighbours is kerned in the bundled font.
const SAME_MEASURE: [&str; 2] = ["Order 12", "Order 21"];

/// The width of a pill holding `text`, laid out alone in its document.
fn alone(text: &str) -> f32 {
    list_of(1, |doc, row, _| pill(doc, row, "pill", text))
        .pill(0)
        .width
}

/// The `at`th ordering of the digits 1 to 5, spaced, each of 120 a
/// string of its own that measures as the others: every ordering has the
/// same digits beside the same spaces. Unspaced, some orderings measure
/// otherwise in the bundled font.
fn ordering(mut at: usize) -> String {
    let mut digits: Vec<char> = "12345".chars().collect();
    let mut order = String::from("Order ");
    for left in (1..=digits.len()).rev() {
        let factorial: usize = (1..left).product();
        order.push(digits.remove(at / factorial % left));
        order.push(' ');
        at %= factorial;
    }
    order.pop();
    order
}

#[test]
fn runs_of_other_strings_that_measure_the_same_are_laid_out_once() {
    // Given: the first and last orderings measure the same, each alone
    assert_eq!(alone(&ordering(0)), alone(&ordering(119)));

    // When: 40 more rows, each pill's text a string of its own
    let more = forty_more(|doc, row, at| pill(doc, row, "pill", &ordering(at)));

    // Then: no box of them was laid out
    assert_eq!(more, 0);
}

/// The slots measured unbroken laying out `rows` rows filled by `fill`.
fn measured_with(rows: usize, fill: impl Fn(&mut Document, NodeId, usize) -> NodeId) -> Vec<usize> {
    MEASURED.take();
    list_of(rows, fill);
    MEASURED.take()
}

#[test]
fn a_list_laid_out_in_bulk_measures_each_run_unbroken_at_most_once() {
    // Given, When: 120 rows, under the list's lane that frames by its
    // count, each later one compared with a first
    let mut measured = measured_with(120, |doc, row, at| pill(doc, row, "pill", &ordering(at)));

    // Then: runs past the first lookups are measured, none twice
    assert!(!measured.is_empty(), "no run was measured");
    let all = measured.len();
    measured.sort_unstable();
    measured.dedup();
    assert_eq!(measured.len(), all, "a run was measured twice");
}

#[test]
fn a_list_too_short_to_frame_by_its_count_measures_no_run_unbroken() {
    // Given: rows of four pills each
    let four = |doc: &mut Document, row: NodeId, at: usize| {
        for pill_at in 0..3 {
            pill(doc, row, "pill", &ordering(at * 3 + pill_at));
        }
        pill(doc, row, "pill", &ordering(at))
    };

    // When, Then: 31 of them, over the lookups a bulk layout needs (the
    // first row's nine boxes holding children, then at least each later
    // row's top), under a lane one child short of framing by its count
    assert_eq!(measured_with(31, four), Vec::<usize>::new());
}

#[test]
fn an_edit_of_one_row_in_a_long_list_measures_no_run_unbroken() {
    // Given: 40 rows laid out
    let mut list = list_of(40, |doc, row, at| pill(doc, row, "pill", &ordering(at)));
    let text = list.doc.children(list.pills[7])[0];

    // When: one row's text changes
    MEASURED.take();
    list.doc.set_text(text, "A much longer label");
    list.doc.update(super::VIEWPORT).expect("updates");

    // Then: the edit took no layout it would not have taken alone
    assert_eq!(MEASURED.take(), Vec::<usize>::new());
}

#[test]
fn a_second_first_of_one_likeness_is_shared_too() {
    // Given: two strings of one length and unbroken measure, which differ
    // at min-content (`runs_that_differ_only_when_asked_narrower...`)
    let texts = ["oo oo oo", "oooo o o"];
    assert_eq!(alone(texts[0]), alone(texts[1]));

    // When: 40 more rows alternating between them
    let more = forty_more(|doc, row, at| slim(doc, row, texts[at % 2]));

    // Then: no box of them was laid out
    assert_eq!(more, 0);
}

/// `text` in a pill in a cell 30 px wide, which the pill overflows to its
/// text's min-content width.
fn slim(doc: &mut Document, row: NodeId, text: &str) -> NodeId {
    let cell = element(doc, row, "slim", None);
    element(doc, cell, "pill", Some(text))
}

#[test]
fn runs_that_differ_only_when_asked_narrower_take_their_own_layout() {
    // Given: two strings of the same letter pairs, so of one unbroken
    // width, whose widest words differ
    let texts = ["oo oo oo", "oooo o o"];
    let unbroken = texts.map(|text| {
        list_of(2, |doc, row, _| pill(doc, row, "pill", text))
            .pill(0)
            .width
    });
    assert_eq!(
        unbroken[0], unbroken[1],
        "the strings must measure the same unbroken"
    );
    let alone = texts.map(|text| {
        list_of(40, |doc, row, _| slim(doc, row, text))
            .pill(0)
            .width
    });
    assert_ne!(alone[0], alone[1], "the strings must differ at min-content");

    // When: rows alternate between them
    let mixed = list_of(40, |doc, row, at| slim(doc, row, texts[at % 2]));

    // Then: each pill is as wide as its own text makes it
    for at in [0, 1, 38, 39] {
        assert_eq!(mixed.pill(at).width, alone[at % 2], "row {at}");
    }
}

#[test]
fn answers_of_one_size_and_another_baseline_are_not_alike() {
    // Given: two answers of one size, their first baselines apart
    let size = Size {
        width: 40.0,
        height: 17.0,
    };
    let mut a = LayoutOutput::from_outer_size(size);
    let mut b = a.clone();
    a.baselines.first = Some(13.0);
    b.baselines.first = Some(14.0);

    // When, Then
    assert!(answers_alike(&a, &a.clone()));
    assert!(!answers_alike(&a, &b));
}

/// A pill's run of text, laid out, and a node of another pill.
fn pill_run() -> (InlineRun, NodeId) {
    let mut list = list_of(2, |doc, row, _| pill(doc, row, "pill", "Refunded"));
    let pill_slot = list.doc.boxes.slot_of(list.pills[0]).expect("a box");
    let mut run = None;
    on_tree(&mut list.doc, |tree| {
        let text = tree.boxes[pill_slot].children[0];
        if let Content::Text(found) = &tree.boxes[text].content {
            run = Some(found.clone());
        }
    });
    (run.expect("the pill holds a run"), list.pills[1])
}

#[test]
fn a_run_that_holds_an_inline_element_is_never_measured_alike() {
    // Given: a pill's run, and the same run holding an inline element
    let (plain, other) = pill_run();
    let mut spanned = plain.clone();
    spanned.spans.push(InlineSpan {
        node: other,
        range: 0..3,
        style: plain.style,
        visible: true,
    });

    // When, Then
    assert!(measured_alike(&plain, &plain.clone()));
    assert!(!measured_alike(&plain, &spanned));
    assert!(!measured_alike(&spanned, &plain));
}

#[test]
fn runs_styled_or_shown_otherwise_are_never_measured_alike() {
    // Given: a pill's run, the same run hidden, and in another size
    let (plain, _) = pill_run();
    let hidden = InlineRun {
        visible: false,
        ..plain.clone()
    };
    let mut larger = plain.clone();
    larger.style.size += 1.0;

    // When, Then
    assert!(!measured_alike(&plain, &hidden));
    assert!(!measured_alike(&plain, &larger));
}

#[test]
fn a_leaf_that_took_another_s_layout_paints_its_own_text() {
    // Given: two strings that measure the same, each alone
    assert_eq!(alone(SAME_MEASURE[0]), alone(SAME_MEASURE[1]));

    // When: rows alternate between them
    let list = list_of(4, |doc, row, at| {
        pill(doc, row, "pill", SAME_MEASURE[at % 2])
    });

    // Then: the later rows were laid out by sharing, no more boxes than
    // one row's, and both strings are painted, twice each
    let one = list_of(1, |doc, row, _| pill(doc, row, "pill", SAME_MEASURE[0]));
    assert_eq!(list.doc.boxes_laid_out(), one.doc.boxes_laid_out());
    let painted = list.doc.painted.as_ref().expect("painted");
    let texts: Vec<String> = (painted.scene().items())
        .filter_map(|(item, _)| match item {
            Item::Text { text, .. } => Some(painted.text(text).text().to_owned()),
            _ => None,
        })
        .collect();
    for text in SAME_MEASURE {
        assert_eq!(
            texts.iter().filter(|t| *t == text).count(),
            2,
            "{text} in {texts:?}"
        );
    }
}
