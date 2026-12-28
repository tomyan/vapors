//! What rounded corners refuse (E752). A rounded member stands only in
//! a root that is a row of the row program's items
//! (`region_row_form.rs`): any other keeps ordinary boxes, as before
//! rounded members were admitted. A rounded root, and a member with a
//! shadow or an outline, are refused as before.

use vapors_dom::{Dom, NodeId};

use super::Refused;
use super::rounded_tests::{VIEWPORT, page, pages};
use crate::layout::region::parity::assert_as_off;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "a root with a rounded member stands only as a row of the row program's items \
    (region_build.rs `admitted`, region_style.rs `rounded`, `root_part`); reproduce: cargo nextest run \
    -p vapors-elements layout::region::rounded_refused_tests";

#[test]
fn a_rounded_root_and_a_member_with_a_shadow_or_an_outline_are_still_refused() {
    // Given
    let mut page = page(false);
    page.doc.update(VIEWPORT).expect("updates");
    let (cell, pill) = (page.cell, page.pills[0]);
    let cases: [(NodeId, &str, Refused); 3] = [
        (pill, "pill shadow", Refused::Shadow(pill)),
        (pill, "pill outline", Refused::Outline(pill)),
        (cell, "cell round", Refused::Rounded(cell)),
    ];

    for (node, class, refused) in cases {
        let plain = if node == cell { "cell" } else { "pill" };
        crate::layout::region::build::take_refused();
        // When
        page.doc.set_attribute(node, "class", class);
        page.doc.update(VIEWPORT).expect("updates");

        // Then: the build guard names why, and no region stands there
        let noted = crate::layout::region::build::take_refused();
        assert!(
            noted.contains(&(cell, Some(refused))),
            "{class}: {noted:?}; {FIX}"
        );
        let stands = page.doc.boxes.regions.record(cell).is_some();
        assert!(!stands, "{class}; {FIX}");
        page.doc.set_attribute(node, "class", plain);
    }
}

#[test]
fn a_rounded_member_outside_a_row_of_program_items_keeps_its_cell_on_ordinary_boxes() {
    // a rounded member that is no pill (a width, its text justified, as
    // a list row's avatar); a pill in a cell that is no flex row
    for (target, class) in [("pill", "pill avatar"), ("cell", "cell blockcell")] {
        // Given
        let mut pages = pages();
        crate::layout::region::build::take_refused();

        // When
        for page in &mut pages {
            let node = if target == "pill" {
                page.pills[0]
            } else {
                page.cell
            };
            page.doc.set_attribute(node, "class", class);
            page.doc.update(VIEWPORT).expect("updates");
        }

        // Then: refused for its rounded member, the page as regions off
        let [off, on] = &pages;
        let noted = crate::layout::region::build::take_refused();
        let rounded = noted.iter().any(|&(root, why)| {
            root == on.cell
                && matches!(why, Some(Refused::Rounded(member)) if on.pills.contains(&member))
        });
        assert!(rounded, "{class}: {noted:?}; {FIX}");
        assert!(
            on.doc.boxes.regions.record(on.cell).is_none(),
            "{class}; {FIX}"
        );
        assert_as_off(&off.doc, &on.doc, &format!("{class}; {FIX}"));
        assert!(
            off.doc.region_record(off.cell).is_err(),
            "{class}: the record check agrees; {FIX}"
        );
    }
}
