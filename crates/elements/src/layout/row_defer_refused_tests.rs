//! An update that reaches the pass limit: deferral is refused for the
//! document and every row is built, in that update.

use super::*;

#[test]
fn an_update_that_does_not_settle_builds_every_row_and_defers_none_again() {
    // Given: a page with rows deferred, and every settle made to
    // answer that another pass is owed
    let (mut full, mut skip) = (page(false), page(true));
    assert!(deferred(&skip) > 40, "rows are deferred; {FIX}");
    skip.doc.borrow_mut().force_row_passes(true);

    // When: an update that would defer
    both(&mut full, &mut skip, "a scroll past the limit", |page| {
        scroll(page, 900.0);
    });

    // Then: the page is the full build's, with every row built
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
