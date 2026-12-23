//! A row's set-once holes keep the `Document` alive as their effects
//! did (E554): the row's disposal scope shares one clone of the dom, so
//! a caller that drops its handle first still sees the document, and
//! the listener closures it holds, live until the row is disposed. Each
//! test compares a hole page with its all-effects control (main's
//! behaviour), in both drop orders and with nested keyed rows.

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use vapors_elements::Document;
use vapors_signals::Signal;

use super::hole_mount::document;
use super::hole_pages::listen_effect_row::{ListenEffectRow, ListenEffectRowProps};
use super::hole_pages::listen_effect_rows::{ListenEffectRows, ListenEffectRowsProps};
use super::hole_pages::listen_row::{ListenRow, ListenRowProps};
use super::hole_pages::listen_rows::{ListenRows, ListenRowsProps};
use super::hole_probe::drops;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "the shared dom clone is kept by vapors_dom::kept_dom::keep, called from crates/compiler/src/codegen/text.rs; reproduce: cargo nextest run -p vapors-gui-bench-app listen_rows";

/// One step's observation: what dropped, and whether the document lives.
type Seen = (Vec<usize>, bool);

type Mount = fn(&Rc<RefCell<Document>>) -> Box<dyn Any>;

fn hole_row(dom: &Rc<RefCell<Document>>) -> Box<dyn Any> {
    let body = dom.borrow().body();
    Box::new(ListenRow::mount(dom, body, ListenRowProps { index: 7 }))
}

fn effect_row(dom: &Rc<RefCell<Document>>) -> Box<dyn Any> {
    let body = dom.borrow().body();
    Box::new(ListenEffectRow::mount(
        dom,
        body,
        ListenEffectRowProps { index: 7 },
    ))
}

/// Mounts one row, then drops the caller's document handle and the row
/// in the order given, observing after the mount and each drop.
fn observe(mount: Mount, document_first: bool) -> Vec<Seen> {
    let (dom, _body) = document();
    let weak = Rc::downgrade(&dom);
    let seen = move || (drops(), weak.upgrade().is_some());
    let row = mount(&dom);
    let mut steps = vec![seen()];
    if document_first {
        drop(dom);
        steps.push(seen());
        drop(row);
    } else {
        drop(row);
        steps.push(seen());
        drop(dom);
    }
    steps.push(seen());
    steps
}

#[test]
fn dropping_the_document_handle_first_keeps_it_until_the_row_is_disposed() {
    // Given
    let control = observe(effect_row, true);

    // When
    let set_once = observe(hole_row, true);

    // Then
    assert_eq!(set_once, control, "{FIX}");
}

#[test]
fn dropping_the_row_first_frees_the_document_with_its_last_handle() {
    // Given
    let control = observe(effect_row, false);

    // When
    let set_once = observe(hole_row, false);

    // Then
    assert_eq!(set_once, control, "{FIX}");
}

/// Keyed rows under an `{if}`, mounted by `mount`, with their signals.
type Nested = fn(&Rc<RefCell<Document>>, Signal<Vec<usize>>, Signal<bool>) -> Box<dyn Any>;

fn hole_rows(
    dom: &Rc<RefCell<Document>>,
    keys: Signal<Vec<usize>>,
    shown: Signal<bool>,
) -> Box<dyn Any> {
    let body = dom.borrow().body();
    Box::new(ListenRows::mount(
        dom,
        body,
        ListenRowsProps { keys, shown },
    ))
}

fn effect_rows(
    dom: &Rc<RefCell<Document>>,
    keys: Signal<Vec<usize>>,
    shown: Signal<bool>,
) -> Box<dyn Any> {
    let body = dom.borrow().body();
    Box::new(ListenEffectRows::mount(
        dom,
        body,
        ListenEffectRowsProps { keys, shown },
    ))
}

/// The caller drops its document handle, then a row is removed, the
/// `{if}` hidden and the page dropped, observing after each step.
fn observe_nested(mount: Nested) -> Vec<Seen> {
    let (dom, _body) = document();
    let weak = Rc::downgrade(&dom);
    let seen = move || (drops(), weak.upgrade().is_some());
    let (keys, shown) = (Signal::new(vec![0, 1]), Signal::new(true));
    let page = mount(&dom, keys, shown);
    let mut steps = vec![seen()];
    drop(dom);
    steps.push(seen());
    keys.set(vec![0]);
    steps.push(seen());
    shown.set(false);
    steps.push(seen());
    drop(page);
    steps.push(seen());
    steps
}

/// The `{if}` and `{for}` blocks hold dom clones of their own until the
/// page drops, so this catches a row's clone outliving the page, not a
/// missing one (the single-row tests catch that).
#[test]
fn nested_keyed_rows_free_the_document_where_their_effects_did() {
    // Given
    let control = observe_nested(effect_rows);

    // When
    let set_once = observe_nested(hole_rows);

    // Then
    assert_eq!(set_once, control, "{FIX}");
}
