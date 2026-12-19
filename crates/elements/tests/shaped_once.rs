//! A run is shaped once per text, styles, visibility and scale,
//! whichever node holds it: a page of equal labels shapes one, and
//! each width layout asks for is broken from that one shaping.

use crate::support;

use support::narrow_list::{List, ROWS, VIEW, list, row};
use support::{document, element, text, viewport};
use vapors_dom::Dom;
use vapors_elements::Document;
use vapors_elements::ElementError;

/// `count` flex rows, each holding `label` in a `b` in a span and a
/// distinct number in another span: two runs per row, the label's
/// with an inline element of its own row.
fn rows(count: usize, label: &str) -> Document {
    let mut doc = document();
    doc.add_stylesheet("rows.css", ".row { display: flex; gap: 8px; }")
        .expect("parses");
    let body = doc.body();
    for index in 0..count {
        let row = element(&mut doc, body, "div", "row");
        let span = element(&mut doc, row, "span", "");
        let bold = element(&mut doc, span, "b", "");
        text(&mut doc, bold, label);
        let number = element(&mut doc, row, "span", "");
        text(&mut doc, number, &format!("{index:05}"));
    }
    doc
}

#[test]
fn a_page_of_a_thousand_equal_labels_shapes_the_label_once() {
    // Given
    let mut doc = rows(1000, "Edit");

    // When
    doc.update(viewport(400.0, 600.0)).expect("updates");

    // Then: the label once, and each row's number once
    assert_eq!(doc.texts_shaped(), 1 + 1000);
}

#[test]
fn a_run_laid_out_at_several_widths_is_shaped_once() {
    // Given: a flex item, which Taffy measures at min- and max-content
    let mut doc = rows(1, "Row 1");

    // When
    doc.update(viewport(400.0, 600.0)).expect("updates");

    // Then
    assert_eq!(doc.texts_shaped(), 2);
    assert!(
        doc.text_layouts_built() > doc.texts_shaped(),
        "{}",
        doc.text_layouts_built()
    );
}

#[test]
fn remounted_rows_reuse_only_text_with_matching_style_after_an_empty_update() {
    use support::oracle::assert_matches_full;

    // Given
    let list = list(8, &format!("{ROWS} .large {{ font-size: 28px; }}"));
    for &old in &list.rows {
        list.doc.borrow_mut().remove(old);
    }
    list.update();

    // When
    {
        let mut doc = list.doc.borrow_mut();
        for (index, &old) in list.rows.iter().enumerate() {
            let new = row(&mut doc, &format!("row {index}"));
            assert_ne!(new, old);
            if index == 0 {
                doc.set_attribute(new, "class", "row large");
            }
            doc.append(list.parent, new);
        }
    }
    list.update();

    // Then
    assert_eq!(list.doc.borrow().texts_shaped(), 1);
    assert_matches_full(&list.doc, VIEW(), "remounted rows with one larger label");
}

fn emptied_list() -> List {
    let list = list(8, ROWS);
    for &old in &list.rows {
        list.doc.borrow_mut().remove(old);
    }
    list.update();
    list
}

fn assert_removed_runs_reshaped(list: &List) {
    let mut doc = list.doc.borrow_mut();
    for index in 0..list.rows.len() {
        let new = row(&mut doc, &format!("row {index}"));
        doc.append(list.parent, new);
    }
    doc.update(VIEW()).expect("remount succeeds");
    assert_eq!(doc.texts_shaped(), list.rows.len());
}

#[test]
fn successful_update_after_shrink_sweeps_removed_runs() {
    // Given
    let list = emptied_list();

    // When
    list.update();

    // Then
    assert_removed_runs_reshaped(&list);
}

#[test]
fn refused_update_after_shrink_sweeps_removed_runs() {
    // Given
    let list = emptied_list();
    let mut doc = list.doc.borrow_mut();
    let invalid = element(&mut doc, list.parent, "unknown", "");

    // When: tree checks run after the text cache begins.
    let errors = doc.update(VIEW()).err().expect("unsupported tag refused");
    assert!(
        matches!(errors.as_slice(), [ElementError::UnsupportedTag(message)] if message.contains("unknown"))
    );
    doc.remove(invalid);
    drop(doc);

    // Then
    assert_removed_runs_reshaped(&list);
}

#[test]
fn narrower_remount_breaks_again_without_shaping() {
    // Given
    let mut doc = document();
    let parent = doc.body();
    let mount = |doc: &mut Document| {
        (0..30)
            .map(|i| {
                let id = element(doc, parent, "div", "");
                text(doc, id, &format!("Order 00 item {i:04}"));
                id
            })
            .collect::<Vec<_>>()
    };
    let rows = mount(&mut doc);
    doc.update(viewport(85.0, 600.0)).expect("updates");
    for id in rows {
        doc.remove(id);
    }
    doc.update(viewport(85.0, 600.0)).expect("updates");

    // When
    mount(&mut doc);
    let narrow = viewport(62.0, 600.0);
    doc.update(narrow).expect("updates");

    // Then
    assert_eq!((doc.texts_shaped(), doc.text_layouts_built()), (0, 30));
    support::oracle::assert_matches_full(
        &std::rc::Rc::new(std::cell::RefCell::new(doc)),
        narrow,
        "width changed",
    );
}
