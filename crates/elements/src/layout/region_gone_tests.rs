//! Which kept records an update checks for a root no longer standing as
//! a region (E634 F1): only those whose boxes it built or freed, so an
//! update's cost does not grow with the regions it left alone.

use crate::document::Document;
use crate::update::Viewport;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "keep_regions checks only the records whose root this update built or freed \
    (layout/region_held.rs regions_gone); reproduce: cargo nextest run -p vapors-elements layout::region::gone";

const VIEWPORT: Viewport = Viewport {
    width: 300.0,
    height: 200.0,
    scale: 1.0,
};

/// `count` alike cards, each a hinted root over two lines, updated once.
fn cards(count: usize) -> Document {
    let card: &[(&str, &str)] = &[("line", "Ada"), ("line", "Lovelace")];
    super::reuse_tests::page(&vec![card; count], false, |_| {})
}

#[test]
fn an_idle_update_checks_no_kept_record() {
    // Given
    let mut doc = cards(50);
    assert_eq!(
        doc.boxes.regions.records().count(),
        50,
        "every card stands; {FIX}"
    );

    // When
    doc.update(VIEWPORT).expect("updates");

    // Then
    assert_eq!(
        doc.boxes.region_counts.standing_checks, 0,
        "an idle update checked kept records; {FIX}"
    );
}

#[test]
fn an_edit_to_one_card_checks_only_the_records_it_rebuilt() {
    // Given
    let mut doc = cards(50);
    let card = doc.children(doc.body())[7];
    let line = doc.children(card)[0];
    let text = doc.children(line)[0];

    // When
    vapors_dom::Dom::set_text(&mut doc, text, "Grace");
    doc.update(VIEWPORT).expect("updates");

    // Then: the edited card's root, built again, and nothing of the 49 left alone
    assert_eq!(
        doc.boxes.region_counts.standing_checks, 1,
        "an edit to one card checked other cards' records; {FIX}"
    );
}
