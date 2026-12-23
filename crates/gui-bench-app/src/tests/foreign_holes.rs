//! On a Dom other than `Document` every text hole keeps its effect
//! (E544): the generated `Document` check is false, so the rows of
//! `hole_rows.wisp` hold as many owners and nodes as the control rows,
//! and show the same markup.

use std::cell::RefCell;
use std::rc::Rc;

use vapors_dom::recording::RecordingDom;
use vapors_signals::Signal;

use super::hole_pages::effect_rows::{EffectRows, EffectRowsProps};
use super::hole_pages::hole_rows::{HoleRows, HoleRowsProps};
use super::hole_probe::owners;

/// The one recorded row owner's entries, and the page's markup.
fn entries_and_html(dom: &Rc<RefCell<RecordingDom>>) -> (usize, String) {
    let recorded = owners();
    assert_eq!(recorded.len(), 1, "one row mounted, so one owner recorded");
    (recorded[0].held_entries(), dom.borrow().to_html())
}

#[test]
fn on_a_recording_dom_every_hole_keeps_its_effect() {
    // Given
    let control = Rc::new(RefCell::new(RecordingDom::new()));
    let root = control.borrow().root();
    let props = EffectRowsProps {
        keys: Signal::new(vec![0]),
        live: Signal::new(0),
    };
    let _control_page = EffectRows::mount(&control, root, props);
    let with_effects = entries_and_html(&control);

    // When
    let dom = Rc::new(RefCell::new(RecordingDom::new()));
    let root = dom.borrow().root();
    let props = HoleRowsProps {
        keys: Signal::new(vec![0]),
        live: Signal::new(0),
    };
    let _page = HoleRows::mount(&dom, root, props);

    // Then
    assert_eq!(
        entries_and_html(&dom),
        with_effects,
        "off Document no hole is set once; reproduce: cargo nextest run -p vapors-gui-bench-app on_a_recording_dom"
    );
}
