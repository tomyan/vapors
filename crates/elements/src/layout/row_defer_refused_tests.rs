//! An update that reaches the pass limit: deferral is refused for the
//! document and every row is built, in that update.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Level, Metadata, Subscriber};

use super::*;

/// Counts the events reported at the error level.
#[derive(Clone, Default)]
struct Errors(Arc<AtomicUsize>);

impl Subscriber for Errors {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }
    fn record(&self, _: &Id, _: &Record<'_>) {}
    fn record_follows_from(&self, _: &Id, _: &Id) {}
    fn event(&self, event: &Event<'_>) {
        if *event.metadata().level() == Level::ERROR {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }
    fn enter(&self, _: &Id) {}
    fn exit(&self, _: &Id) {}
}

#[test]
fn an_update_that_does_not_settle_builds_every_row_and_defers_none_again() {
    // Given: a page with rows deferred, and every settle made to
    // answer that another pass is owed
    let (mut full, mut skip) = (page(false), page(true));
    assert!(deferred(&skip) > 40, "rows are deferred; {FIX}");
    skip.doc.borrow_mut().force_row_passes(true);

    // When: an update that would defer
    let errors = Errors::default();
    tracing::subscriber::with_default(errors.clone(), || {
        both(&mut full, &mut skip, "a scroll past the limit", |page| {
            scroll(page, 900.0);
        });
    });

    // Then: one error is reported, and the page is the full build's,
    // with every row built
    assert_eq!(errors.0.load(Ordering::Relaxed), 1, "one error reported");
    assert!(skip.doc.borrow().rows_refused(), "deferral is refused");
    assert_eq!(deferred(&skip), 0, "every row is built; {FIX}");

    // When: later updates, the settle answering for itself again
    skip.doc.borrow_mut().force_row_passes(false);
    let repeated = skip.doc.borrow().updates_repeated();
    both(&mut full, &mut skip, "a scroll back", |page| {
        scroll(page, 0.0);
    });
    both(&mut full, &mut skip, "a rename", |page| {
        let text = text_of(page, 50, 1);
        page.doc.borrow_mut().set_text(text, "Zed");
    });

    // Then: each is one pass that defers nothing
    assert_eq!(deferred(&skip), 0, "no row is deferred again; {FIX}");
    assert_eq!(skip.doc.borrow().updates_repeated(), repeated);
}
