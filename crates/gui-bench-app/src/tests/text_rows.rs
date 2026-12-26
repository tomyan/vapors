//! Rows whose only bindings are holes set once on `Document` (E544):
//! removing one holds its disposal, which owns the dom clone its holes
//! share (E554), and its freed nodes wait for the drain, as
//! `ElementsApp` runs; and an `{if}` shown again remakes them with the
//! same text.

use std::cell::RefCell;
use std::rc::Rc;

use vapors_elements::Document;
use vapors_signals::{Signal, held_count, hold_disposed, reclaim};

use super::hole_mount::{document, elements, row_texts};
use super::hole_pages::text_rows::{TextRows, TextRowsProps};
use super::hole_probe::owners;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "see crates/compiler/src/codegen/text.rs; reproduce: cargo nextest run -p vapors-gui-bench-app text_rows";

/// Text rows mounted under an `{if}`, with the signals that drive them.
struct TextPage {
    dom: Rc<RefCell<Document>>,
    keys: Signal<Vec<usize>>,
    shown: Signal<bool>,
    /// Kept alive: dropping it disposes the page and its blocks.
    _page: TextRows,
}

/// Text rows with `keys` under an `{if}` that is shown.
fn mounted(keys: Vec<usize>) -> TextPage {
    let (dom, body) = document();
    // node by node: these tests pin the set-once path's disposal (E554),
    // which an instance (E712) does not have
    dom.borrow_mut().set_instances(false);
    let (keys, shown) = (Signal::new(keys), Signal::new(true));
    let page = TextRows::mount(&dom, body, TextRowsProps { keys, shown });
    TextPage {
        dom,
        keys,
        shown,
        _page: page,
    }
}

/// Each row's texts, in document order.
fn texts(dom: &Rc<RefCell<Document>>) -> Vec<Vec<String>> {
    let dom = dom.borrow();
    let body = dom.body();
    let section = elements(&dom, elements(&dom, body)[0]);
    let rows = section
        .first()
        .map(|&list| elements(&dom, list))
        .unwrap_or_default();
    rows.iter().map(|&row| row_texts(&dom, row)).collect()
}

/// Turns holding on or off for `dom` and the signals, as `ElementsApp` does.
fn hold(dom: &Rc<RefCell<Document>>, on: bool) {
    hold_disposed(on);
    dom.borrow_mut().hold_freed(on);
}

#[test]
fn a_removed_row_of_set_once_holes_holds_its_disposal_for_the_shared_dom() {
    // Given
    let TextPage {
        dom, keys, _page, ..
    } = mounted(vec![0, 1]);
    hold(&dom, true);

    // When
    keys.set(vec![0]);
    let (disposals, nodes) = (held_count(), dom.borrow().held_count());
    let signals_left = reclaim(usize::MAX);
    let nodes_left = dom.borrow_mut().reclaim(usize::MAX);
    hold(&dom, false);

    // Then
    assert_eq!(
        disposals, 1,
        "the row's disposal holds the dom clone its holes share (E554), held as its effects' was; reproduce: cargo nextest run -p vapors-gui-bench-app a_removed_row_of_set_once_holes"
    );
    assert!(nodes > 0, "its freed nodes still wait for the drain; {FIX}");
    assert!(!signals_left && !nodes_left, "reclaim drops them; {FIX}");
    let _ = owners();
}

#[test]
fn an_if_shown_again_remakes_its_rows_with_the_same_text() {
    // Given
    let TextPage {
        dom, shown, _page, ..
    } = mounted(vec![3, 4]);
    let before = texts(&dom);

    // When
    shown.set(false);
    let hidden = texts(&dom);
    shown.set(true);

    // Then
    let expected = vec![
        vec!["#3".to_string(), "Ada".into()],
        vec!["#4".into(), "Ada".into()],
    ];
    assert_eq!(before, expected, "{FIX}");
    assert!(hidden.is_empty(), "{hidden:?}; {FIX}");
    assert_eq!(texts(&dom), expected, "{FIX}");
    let _ = owners();
}
