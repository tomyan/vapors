//! A custom property set by an ancestor over deferred node-free rows,
//! with nothing else changed: no member's used style changes, its
//! computed style does, so each instance takes the new styles
//! (`instance_restyle.rs`) and `computed_style` answers the new value.
//! A deferred row's root is marked for it: unmarked, the row's record
//! would hold the old styles and the check after each pass (`row_defer_written.rs`) would panic.
//! The page against the same page with every box built.

use vapors_dom::Dom;

use super::super::{both, deferred};
use super::{FIX, ROWS, pages};

#[test]
fn an_ancestor_custom_property_over_deferred_node_free_rows_shows_as_the_full_build_and_is_computed()
 {
    // Given: a sheet giving the names a custom property under `.cp`
    let (mut full, mut skip) = pages();
    let deferred_before = deferred(&skip);
    assert!(deferred_before > ROWS / 2, "rows defer\n{FIX}");
    both(
        &mut full,
        &mut skip,
        "the custom-property sheet added",
        |page| {
            let mut doc = page.doc.borrow_mut();
            doc.add_stylesheet("custom.css", ".cp .fname { --unread: 1px; }")
                .expect("parses");
        },
    );

    // When: the scroller's class sets it, and nothing else
    both(
        &mut full,
        &mut skip,
        "the scroller's class written",
        |page| {
            let scroller = page.scroller;
            page.doc
                .borrow_mut()
                .set_attribute(scroller, "class", "scroller cp");
        },
    );

    // Then: `both` found the pages the same; the last row is still
    // deferred and its name's computed style holds the new property
    assert_eq!(
        deferred(&skip),
        deferred_before,
        "the same rows deferred\n{FIX}"
    );
    let doc = skip.doc.borrow();
    let name = doc.children(skip.rows[ROWS - 1])[0];
    let computed = doc.computed_style(name).expect("the name is styled");
    assert!(
        computed.custom("--unread").is_some(),
        "computed_style answers the new custom property\n{FIX}"
    );
}
