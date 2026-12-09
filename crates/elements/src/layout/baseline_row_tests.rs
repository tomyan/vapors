//! A byline in a non-component document compared to ordinary fresh flex at each width.
use crate::layout::lane_page::{VIEWPORT, element, page};
use crate::{Document, Viewport};
use vapors_dom::{Dom, NodeId, StyleKey, Winners};

static BYLINE: StyleKey = StyleKey {
    site: "profile.wisp:1:1",
    scope: None,
    tag: "div",
    classes: &["byline"],
    toggles: &[],
    style: None,
    attributes: &[],
    bound: &[],
    winners: Winners::Unanalysed,
};
const CSS: &str = "body {margin:0;} .byline {display:flex;align-items:baseline;gap:8px;height:30px;} .byline > div {line-height:20px;} .detail {font-size:11px;}";
fn byline(hint: bool, label: &str, css: &str) -> (Document, NodeId) {
    let mut byline = None;
    let doc = page(&format!("{CSS}{css}"), |doc, root| {
        let row = if hint {
            doc.create_baseline_text_row(&BYLINE)
        } else {
            doc.create_keyed_element(&BYLINE)
        };
        doc.append(root, row);
        element(doc, row, "name", Some(label));
        element(doc, row, "detail", Some("second item"));
        byline = Some(row);
    });
    (doc, byline.unwrap())
}
pub(super) fn resize(doc: &mut Document, width: f32) {
    doc.update(Viewport { width, ..VIEWPORT }).unwrap();
}
pub(super) fn boxes(doc: &Document, row: NodeId) -> Vec<taffy::Layout> {
    let boxes = &doc.boxes.placed.boxes;
    let root = doc.boxes.slot_of(row).unwrap();
    let mut slots = vec![root];
    let mut pos = 0;
    while pos < slots.len() {
        slots.extend(boxes[slots[pos]].children.iter().copied());
        pos += 1;
    }
    slots.iter().map(|&s| boxes[s].layout).collect()
}
pub(super) fn final_answer(doc: &Document, row: NodeId) -> taffy::LayoutOutput {
    let slot = doc.boxes.slot_of(row).unwrap();
    let node = &doc.boxes.placed.boxes[slot];
    let mut cache = node.cache.clone();
    node.asked
        .iter()
        .rev()
        .filter(|a| a.input.run_mode == taffy::RunMode::PerformLayout)
        .find_map(|a| cache.get(&a.input))
        .expect("the newly placed row has a final answer")
}
#[test]
fn a_byline_reuses_the_two_labels_only_while_they_fit_at_their_natural_widths() {
    // Given
    let (mut doc, row) = byline(true, "Ada Lovelace", "");
    let initial = boxes(&doc, row);
    let fit = initial[2].location.x + initial[2].size.width;
    let mut previous = 300.;
    // When / Then
    for (index, w) in [280., fit.next_down(), fit, fit.next_up(), 210., 290.]
        .into_iter()
        .enumerate()
    {
        let (mut ordinary, reference) = byline(false, "Ada Lovelace", "");
        resize(&mut ordinary, previous);
        resize(&mut ordinary, w);
        resize(&mut doc, w);
        assert_eq!(boxes(&doc, row), boxes(&ordinary, reference), "width={w}");
        assert_eq!(
            final_answer(&doc, row),
            final_answer(&ordinary, reference),
            "baseline and overflow at {w}"
        );
        if index == 0 {
            assert!(
                doc.update_counts().boxes_laid_out < ordinary.update_counts().boxes_laid_out,
                "hint must avoid a real dispatch: hinted={} ordinary={}",
                doc.update_counts().boxes_laid_out,
                ordinary.update_counts().boxes_laid_out
            );
        }
        previous = w;
    }
}
#[test]
fn edits_after_a_hit_revalidate_the_label_style_and_text() {
    // Given
    let (mut doc, row) = byline(true, "Ada Lovelace", "");
    resize(&mut doc, 270.);
    // When
    let name = doc.children(row)[0];
    let text = doc.children(name)[0];
    doc.set_text(
        text,
        "Long name with several opportunities to wrap at a smaller width",
    );
    let css = ".byline > .name {font-size:21px; line-height:26px; padding-left:2%;}";
    doc.add_stylesheet("edited", css).unwrap();
    // Then
    for w in [251., 130., 295.] {
        let (mut ordinary, reference) = byline(
            false,
            "Long name with several opportunities to wrap at a smaller width",
            css,
        );
        resize(&mut doc, w);
        resize(&mut ordinary, w);
        assert_eq!(boxes(&doc, row), boxes(&ordinary, reference));
    }
}

#[test]
fn changing_only_one_labels_font_recomputes_its_baseline_after_reuse() {
    // Given
    let (mut doc, row) = byline(true, "Ada Lovelace", "");
    resize(&mut doc, 270.);
    let before = boxes(&doc, row);
    // When
    let css = ".byline > .detail {font-size:25px; line-height:32px;}";
    let detail = doc.children(row)[1];
    doc.set_attribute(detail, "style", "font-size:25px;line-height:32px;");
    // Then
    for w in [250., 265.] {
        let (mut ordinary, reference) = byline(false, "Ada Lovelace", css);
        resize(&mut doc, w);
        resize(&mut ordinary, w);
        let current = boxes(&doc, row);
        assert_eq!(current, boxes(&ordinary, reference));
        assert_ne!(before[2].size.height, current[2].size.height);
        assert_eq!(final_answer(&doc, row), final_answer(&ordinary, reference));
    }
}

#[test]
fn flex_growth_and_end_alignment_take_the_generic_path() {
    // Given / When / Then
    for style in [
        ".byline > .name {flex-grow:1;}",
        ".byline {justify-content:flex-end;}",
        ".byline {flex-direction: row-reverse;}",
        ".byline {gap:10%;}",
    ] {
        let (mut hinted, row) = byline(true, "Ada Lovelace", style);
        let (mut ordinary, reference) = byline(false, "Ada Lovelace", style);
        resize(&mut hinted, 275.);
        resize(&mut ordinary, 275.);
        assert_eq!(
            hinted.update_counts().boxes_laid_out,
            ordinary.update_counts().boxes_laid_out,
            "{style}"
        );
        assert_eq!(boxes(&hinted, row), boxes(&ordinary, reference));
    }
}

#[test]
fn equal_width_edits_preserve_isolation_after_an_eligible_or_declined_resize() {
    for css in ["", ".byline {justify-content:flex-end;}"] {
        compare_equal_width_edit(css);
    }
}

fn compare_equal_width_edit(css: &str) {
    // Given
    let eligible = css.is_empty();
    let css = format!(".name {{font-family:monospace;}}{css}");
    let css = css.as_str();
    let (mut doc, row) = byline(true, "Old", css);
    let (mut ordinary, reference) = byline(false, "Old", css);
    for (page, parent, expect_reuse) in
        [(&mut doc, row, eligible), (&mut ordinary, reference, false)]
    {
        resize(page, 275.);
        let label = page.children(parent)[0];
        let text = page.children(label)[0];
        page.set_text(text, "Author 1");
        resize(page, 275.);
        let width = if eligible { 274.5 } else { 275. };
        resize(page, width);
        let slot = page.boxes.slot_of(parent).unwrap();
        assert_eq!(
            page.boxes.placed.boxes[slot].baseline_row_reused, expect_reuse,
            "{css}"
        );
        // When
        page.set_text(text, "Author 2");
        resize(page, width);
    }
    // Then
    assert_eq!(doc.update_counts().owners_isolated, 1, "{css}");
    assert!(doc.update_counts().layout_calls <= ordinary.update_counts().layout_calls);
    assert_eq!(boxes(&doc, row), boxes(&ordinary, reference));
    for width in [260., 52., 240.] {
        resize(&mut doc, width);
        let (mut fresh, expected) = byline(false, "Author 2", css);
        resize(&mut fresh, width);
        assert_eq!(boxes(&doc, row), boxes(&fresh, expected));
        assert_eq!(final_answer(&doc, row), final_answer(&fresh, expected));
    }
}
