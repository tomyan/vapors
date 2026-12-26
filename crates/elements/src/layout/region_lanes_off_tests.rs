//! Region trees are laid out without lanes (E638 (i)): a region holds a
//! handful of members, where a lane's bookkeeping costs more than the
//! Taffy layout it would spare; the lanes stay the main tree's path for
//! long lists.

use vapors_text::FontSystem;

use crate::document::Document;
use crate::layout::lane_page::element;
use crate::layout::region::parity::assert_as_off;
use crate::update::Viewport;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "a region tree is laid out with lanes off (layout/region_eval.rs RegionShared); \
    reproduce: cargo nextest run -p vapors-elements layout::region::lanes_off";

const VIEWPORT: Viewport = Viewport {
    width: 300.0,
    height: 200.0,
    scale: 1.0,
};

/// The page's style: lines that wrap at narrow widths, and type set on
/// the card and inherited by its lines.
const CSS: &str = "body { margin: 0 } .card { padding: 4px; font-size: 15px; line-height: 1.4; color: #234 } \
    .column { display: flex; flex-direction: column } .line { padding: 2px }";

/// `cards` hinted cards under body, each a block of `lines` block lines
/// in a flex column: containers a lane lays out in the main tree.
fn page(cards: usize, lines: usize) -> Document {
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    for card_at in 0..cards {
        let card = element(&mut doc, body, "card", None);
        doc.arena
            .get_mut(card, "hint")
            .element_mut()
            .expect("an element")
            .region_hint = true;
        let column = element(&mut doc, card, "column", None);
        for line in 0..lines {
            element(
                &mut doc,
                column,
                "line",
                Some(&format!(
                    "line {line} of card {card_at}, long enough to wrap when the page is narrow"
                )),
            );
        }
    }
    doc.add_stylesheet("page.css", CSS).expect("parses");
    doc
}

#[test]
fn a_region_tree_lays_out_no_lane() {
    // Given
    let mut doc = page(4, 12);

    // When
    doc.update(VIEWPORT).expect("updates");

    // Then
    assert_eq!(
        doc.boxes.regions.records().count(),
        4,
        "every card stands as a region; {FIX}"
    );
    assert_eq!(
        doc.boxes.region_counts.nested_lanes, 0,
        "a region tree laid a lane out; {FIX}"
    );
}

/// The page with regions off and on, each updated at `widths` in turn
/// after `edit` (given the page and the update's index), the two
/// compared after every update.
fn assert_as_off_through(widths: &[f32], edit: impl Fn(&mut Document, usize)) {
    let [mut off, mut on] = [true, false].map(|regions_off| {
        let mut doc = page(4, 6);
        doc.boxes.regions_off = regions_off;
        doc
    });
    for (at, &width) in widths.iter().enumerate() {
        for doc in [&mut off, &mut on] {
            edit(doc, at);
            doc.update(Viewport { width, ..VIEWPORT }).expect("updates");
        }
        assert_as_off(&off, &on, &format!("update {at}, {width} px wide; {FIX}"));
    }
}

/// The text of line `line` of card `card`.
fn line_text(doc: &Document, card: usize, line: usize) -> vapors_dom::NodeId {
    let card = doc.children(doc.body())[card];
    let column = doc.children(card)[0];
    let line = doc.children(column)[line];
    doc.children(line)[0]
}

#[test]
fn wrapped_lines_lay_out_as_with_regions_off() {
    // Given / When / Then: wide, then narrow enough that every line wraps
    assert_as_off_through(&[300.0, 120.0], |_, _| {});
}

#[test]
fn inherited_type_lays_out_as_with_regions_off_through_width_changes() {
    // Given / When / Then: the lines take their type from the card, at each width
    assert_as_off_through(&[300.0, 160.0, 240.0, 300.0], |_, _| {});
}

#[test]
fn edits_to_two_cards_in_one_update_lay_out_as_with_regions_off() {
    // Given / When / Then: lines in two cards edited together, one to wrap
    assert_as_off_through(&[300.0, 300.0, 200.0], |doc, at| {
        if at == 1 {
            vapors_dom::Dom::set_text(doc, line_text(doc, 0, 2), "short");
            vapors_dom::Dom::set_text(
                doc,
                line_text(doc, 3, 4),
                "a much longer line than before, which wraps at this width",
            );
        }
    });
}
