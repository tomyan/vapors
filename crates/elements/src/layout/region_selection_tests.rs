//! Production's selection (`region_build.rs` `rows_only`): of the roots
//! the compiler hints, only a row in the row program's form stands as a
//! region; any other is laid out by ordinary boxes, as main lays it out,
//! and a change under it builds what main builds.

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::layout::lane_page::element;
use crate::layout::region::Refused;
use crate::layout::region::build::{production_selection, take_refused};
use crate::layout::region::parity::assert_as_off;
use crate::update::Viewport;

/// Where a failure here points, and how to rerun it.
pub(super) const FIX: &str = "outside this crate's tests only a root in the row program's form stands as a region \
    (layout/region_build.rs rows_only, admitted); reproduce: cargo nextest run -p vapors-elements \
    layout::region::selection_tests";

pub(super) const VIEWPORT: Viewport = Viewport {
    width: 600.0,
    height: 400.0,
    scale: 1.0,
};

/// A row in the form (`.row`), a flex row with padding (`.padded`), a
/// block of lines (`.card`), and a row holding an item with a border
/// (`.row` with an `.edged` item).
pub(super) const CSS: &str = "body { margin: 0 } .row { display: flex; align-items: center; height: 30px; gap: 4px } \
    .padded { padding: 4px } .card { font-size: 15px } .line { line-height: 20px } \
    .edged { border: 1px solid #234 } .wide { height: 40px }";

/// A hinted element of class `class` under body holding an item of class
/// `item` for each of `texts`.
pub(super) fn hinted(doc: &mut Document, class: &str, item: &str, texts: &[&str]) -> NodeId {
    let body = doc.body();
    let root = element(doc, body, class, None);
    doc.arena
        .get_mut(root, "hint")
        .element_mut()
        .expect("an element")
        .region_hint = true;
    for text in texts {
        element(doc, root, item, Some(text));
    }
    root
}

/// The four hinted roots in a page, regions off or on: a row, a padded
/// row, a card of lines, a row with an edged item.
fn page(regions_off: bool) -> (Document, [NodeId; 4]) {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.boxes.regions_off = regions_off;
    let roots = [
        hinted(&mut doc, "row", "label", &["one", "two"]),
        hinted(&mut doc, "row padded", "label", &["three", "four"]),
        hinted(&mut doc, "card", "line", &["a first line", "a second line"]),
        hinted(&mut doc, "row", "label edged", &["five"]),
    ];
    doc.add_stylesheet("page.css", CSS).expect("parses");
    (doc, roots)
}

pub(super) fn update(doc: &mut Document) {
    doc.update(VIEWPORT).expect("updates");
}

/// The roots standing as regions in `doc`.
pub(super) fn standing(doc: &Document) -> Vec<NodeId> {
    let mut roots: Vec<NodeId> = doc.boxes.regions.records().map(|r| r.root).collect();
    roots.sort_unstable();
    roots
}

#[test]
fn only_the_row_in_the_form_stands_and_the_other_roots_are_laid_out_as_with_regions_off() {
    // Given
    let _production = production_selection();
    let ((mut off, _), (mut on, roots)) = (page(true), page(false));
    take_refused();

    // When
    update(&mut off);
    update(&mut on);

    // Then
    assert_eq!(standing(&on), [roots[0]], "{FIX}");
    let mut refused = take_refused();
    // every build asks the guard, the debug checks' fresh builds too
    refused.retain(|(root, _)| roots.contains(root));
    refused.sort_unstable_by_key(|(root, _)| *root);
    refused.dedup();
    let not_rows = [1, 2, 3].map(|at| (roots[at], Some(Refused::NotARow(roots[at]))));
    assert_eq!(refused, not_rows, "{FIX}");
    assert_as_off(&off, &on, FIX);
    let boxes = |doc: &Document| doc.boxes.placed.boxes.len();
    assert_eq!(
        boxes(&on) + 4,
        boxes(&off),
        "only the standing row's two items and their texts have no box of the main tree; {FIX}"
    );
}

#[test]
fn every_form_the_judge_admits_stands_without_production_selection() {
    // Given: this crate's tests' own selection
    let (mut on, roots) = page(false);

    // When
    update(&mut on);

    // Then
    let mut all = roots.to_vec();
    all.sort_unstable();
    assert_eq!(standing(&on), all, "{FIX}");
}

#[test]
fn a_text_changed_under_a_root_that_is_no_row_builds_what_regions_off_builds() {
    // Given
    let _production = production_selection();
    let ((mut off, _), (mut on, roots)) = (page(true), page(false));
    update(&mut off);
    update(&mut on);

    // When: a line of the card changes
    for doc in [&mut off, &mut on] {
        let line = doc.children(roots[2])[0];
        let text = doc.children(line)[0];
        doc.set_text(text, "a first line, changed");
        update(doc);
    }

    // Then
    assert_eq!(
        on.update_counts().boxes_built,
        off.update_counts().boxes_built,
        "{FIX}"
    );
    assert_as_off(&off, &on, FIX);
}

#[test]
fn a_root_stands_once_its_style_is_a_rows_and_stops_when_it_is_not() {
    // Given: the padded row does not stand
    let _production = production_selection();
    let ((mut off, _), (mut on, roots)) = (page(true), page(false));
    update(&mut off);
    update(&mut on);

    // When / Then: without its padding it stands
    for doc in [&mut off, &mut on] {
        doc.set_attribute(roots[1], "class", "row");
        update(doc);
    }
    assert_eq!(standing(&on), [roots[0], roots[1]], "{FIX}");
    assert_as_off(&off, &on, FIX);

    // When / Then: the first row, padded, stands no longer, and its
    // shape is dropped with its record
    for doc in [&mut off, &mut on] {
        doc.set_attribute(roots[0], "class", "row padded");
        update(doc);
    }
    assert_eq!(standing(&on), [roots[1]], "{FIX}");
    assert_eq!(on.boxes.region_rows.len(), 1, "{FIX}");
    assert_as_off(&off, &on, FIX);
}

#[test]
fn a_change_of_an_item_that_makes_a_root_a_row_is_seen() {
    // Given: the row with an edged item does not stand
    let _production = production_selection();
    let ((mut off, _), (mut on, roots)) = (page(true), page(false));
    update(&mut off);
    update(&mut on);

    // When: the item loses its border
    for doc in [&mut off, &mut on] {
        let item = doc.children(roots[3])[0];
        doc.set_attribute(item, "class", "label");
        update(doc);
    }

    // Then
    assert_eq!(standing(&on), [roots[0], roots[3]], "{FIX}");
    assert_as_off(&off, &on, FIX);
}

#[test]
fn only_a_row_roots_box_may_keep_a_width_free_answer() {
    // Given: every form the judge admits stands (this crate's tests' own
    // selection); each root's own style is width-free
    let (mut on, roots) = page(false);

    // When
    update(&mut on);

    // Then: the row in the form may; the padded row, the card and the
    // row with an edged item, whose members the walk does not see, may not
    let width_free = |root: NodeId| {
        let boxes = &on.boxes.placed.boxes;
        let is_root = |b: &&crate::layout::LayoutBox| matches!(b.content, crate::layout::Content::Element(node) if node == root);
        let own = boxes.iter().find(is_root).expect("the root's box");
        (own.region, own.width_free)
    };
    assert_eq!(
        roots.map(width_free),
        [(true, true), (true, false), (true, false), (true, false)],
        "{FIX}"
    );
}
