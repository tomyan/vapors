//! After the present, the app drops what removals and disposals held,
//! a budget at a time, and wakes the task waker while some is left.

use std::cell::RefCell;
use std::rc::Rc;

use vapors_dom::{Dom, NodeId};
use vapors_elements::Document;
use vapors_platform::{App, Platform};
use vapors_signals::{Owner, Signal, held_count, on_cleanup};
use vapors_text::FontSystem;

use super::ElementsApp;

/// An app over a document holding a group of `children` elements under
/// the body.
fn app_with_group(children: usize) -> (ElementsApp, Rc<RefCell<Document>>, NodeId) {
    let document = Rc::new(RefCell::new(Document::new(FontSystem::bundle_only())));
    let app = ElementsApp::new(Rc::clone(&document));
    let group = {
        let mut doc = document.borrow_mut();
        let group = doc.create_element("div");
        for _ in 0..children {
            let child = doc.create_element("div");
            doc.append(group, child);
        }
        let body = doc.body();
        doc.append(body, group);
        group
    };
    (app, document, group)
}

#[test]
fn a_removal_and_a_disposal_are_held_until_the_app_reclaims() {
    // Given
    let (mut app, document, group) = app_with_group(2);
    let value = Rc::new(());
    let owner = Owner::new();
    let kept = Rc::clone(&value);
    owner.with(|| {
        let _signal = Signal::new(kept);
    });
    owner.dispose();
    document.borrow_mut().remove(group);
    assert_eq!((Rc::strong_count(&value), held_count()), (2, 1), "held");
    assert!(document.borrow_mut().reclaim(0), "the nodes are held");
    let platform = Platform::detached();

    // When
    app.reclaim_some(&platform);

    // Then
    assert_eq!((Rc::strong_count(&value), held_count()), (1, 0));
    assert!(!document.borrow_mut().reclaim(usize::MAX), "no node left");
    assert!(!platform.take_task_wake(), "nothing left, so no wake");
}

#[test]
fn dropping_the_app_drops_held_disposals_and_stops_holding() {
    // Given: a disposal held by the app's holding
    let (app, _document, _group) = app_with_group(0);
    let value = Rc::new(());
    let kept = Rc::clone(&value);
    let owner = Owner::new();
    owner.with(|| {
        let _signal = Signal::new(kept);
    });
    owner.dispose();
    assert_eq!(held_count(), 1, "held");

    // When
    drop(app);

    // Then: dropped, and a later disposal is not held
    assert_eq!((Rc::strong_count(&value), held_count()), (1, 0));
    let later = Owner::new();
    later.with(|| {
        let _signal = Signal::new(Rc::clone(&value));
    });
    later.dispose();
    assert_eq!((Rc::strong_count(&value), held_count()), (1, 0));
}

#[test]
fn more_than_a_budget_held_wakes_the_task_waker_for_the_rest() {
    // Given: more freed nodes than one budget
    let (mut app, document, group) = app_with_group(super::reclaim::BUDGET + 10);
    document.borrow_mut().remove(group);
    let platform = Platform::detached();

    // When
    app.reclaim_some(&platform);

    // Then
    assert!(platform.take_task_wake(), "some left: the waker is woken");
    app.reclaim_some(&platform);
    assert!(
        !platform.take_task_wake(),
        "the second budget took the rest"
    );
}

#[test]
fn a_document_kept_after_its_app_is_dropped_frees_eagerly() {
    // Given
    let (app, document, group) = app_with_group(2);

    // When
    drop(app);
    document.borrow_mut().remove(group);

    // Then
    assert!(!document.borrow_mut().reclaim(0), "nothing held");
}

#[test]
fn a_task_wake_that_only_drops_held_work_asks_for_no_frame() {
    // Given: freed nodes held, and the removal's change already drawn
    let (mut app, document, group) = app_with_group(2);
    document.borrow_mut().remove(group);
    let _ = document.borrow_mut().take_changed();
    let platform = Platform::detached();

    // When
    app.tasks_woken(&platform);

    // Then
    assert!(!document.borrow_mut().reclaim(0), "the wake dropped them");
    assert!(!platform.take_redraw_request(), "and asked for no frame");
}

/// Disposes its owner when dropped, as a hand-written component kept
/// outside its parent's ownership does.
struct DisposesOnDrop(Owner);

impl Drop for DisposesOnDrop {
    fn drop(&mut self) {
        self.0.dispose();
    }
}

#[test]
fn a_disposal_held_while_nodes_drop_still_wakes_the_task_waker() {
    // Given: a removed node whose listener keeps an owner that only drops
    let (mut app, document, group) = app_with_group(0);
    let owner = Owner::new();
    owner.with(|| {
        let _signal = Signal::new(1);
    });
    let kept = DisposesOnDrop(owner);
    {
        let mut doc = document.borrow_mut();
        doc.declare_events(&["click"]);
        doc.listen(
            group,
            "click",
            Box::new(move |_| {
                let _ = &kept;
            }),
        );
        doc.remove(group);
    }
    let platform = Platform::detached();

    // When: the nodes drop, and the listener's drop holds the disposal
    app.reclaim_some(&platform);

    // Then
    assert_eq!(held_count(), 1, "held while the node dropped");
    assert!(platform.take_task_wake(), "so the waker is woken for it");
}

#[test]
fn a_document_change_made_while_reclaiming_asks_for_a_frame() {
    // Given: an owner whose cleanup writes the document, reached only
    // through a held disposal's value (DEC-B-F1)
    let (mut app, document, _group) = app_with_group(0);
    let inner = Owner::new();
    let writer = Rc::clone(&document);
    inner.with(|| {
        on_cleanup(move || {
            let mut doc = writer.borrow_mut();
            let body = doc.body();
            doc.set_attribute(body, "data-cleaned", "yes");
        });
    });
    let outer = Owner::new();
    outer.with(|| {
        let _signal = Signal::new(Rc::new(DisposesOnDrop(inner)));
    });
    outer.dispose();
    let _ = document.borrow_mut().take_changed();
    let platform = Platform::detached();

    // When
    app.reclaim_some(&platform);

    // Then
    assert!(platform.take_redraw_request(), "the change is drawn");
}

#[test]
fn with_nothing_held_reclaiming_leaves_the_change_for_the_event_path() {
    // Given: a changed document and nothing held
    let (mut app, document, _group) = app_with_group(0);
    let platform = Platform::detached();

    // When
    app.reclaim_some(&platform);

    // Then
    assert!(!platform.take_redraw_request(), "nothing asked");
    assert!(document.borrow_mut().take_changed(), "the change is left");
}
