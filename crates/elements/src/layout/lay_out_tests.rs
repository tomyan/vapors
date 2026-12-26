use vapors_text::FontSystem;

use super::*;

#[test]
fn an_empty_box_tree_lays_out_nothing() {
    // Given: no boxes, as html `display: none` builds
    let mut fonts = FontSystem::bundle_only();
    let mut cache = TextCache::default();
    let calcs = Calcs::default();

    // When
    let result = lay_out(
        Placed::default(),
        (&mut fonts, &mut cache),
        1.0,
        (200.0, 100.0),
        &calcs,
        Settling::of(Vec::new()),
        None,
    );

    // Then
    let (placed, work) = result.unwrap_or_else(|failed| panic!("refused: {}", failed.0));
    assert!(placed.boxes.is_empty());
    assert_eq!((work.laid_out, work.calls), (0, 0));
}

/// Three rows of one shell, each holding two absolute boxes placed by
/// their left and top lengths. Body's lane lays the rows out; each
/// row's own lane is declined before it is made, its first child being
/// out of flow (`lane_unmade.rs`), so Taffy's block pass or a shell
/// answers it, and the direct path places its boxes.
const ROWS: &str = ".row { position: relative; height: 20px; }\n\
    .a { position: absolute; left: 10px; top: 5px; }\n\
    .b { position: absolute; left: 40px; top: 0; }\n";

#[test]
fn a_layout_with_lanes_answers_later_rows_from_a_shell_and_places_their_boxes_directly() {
    // Given
    let (mut doc, _) = rows_page();

    // When
    let work = lay_out_afresh(&mut doc, true);

    // Then: the second and third rows took the first one's answer, and
    // each row's two boxes were placed directly
    assert_eq!(work.lanes.shells_answered, 2);
    assert_eq!(work.lanes.boxes_placed_directly, 6);
}

#[test]
fn a_layout_without_lanes_lays_out_every_row_itself_and_places_no_box_directly() {
    // Given: the debug check's fresh layout, which compares with Taffy
    let (mut doc, rows) = rows_page();

    // When
    let work = lay_out_afresh(&mut doc, false);

    // Then
    for row in rows {
        assert!(work.written.laid_out.contains(&row), "row in slot {row}");
    }
    assert_eq!(work.lanes.shells_answered, 0);
    assert_eq!(work.lanes.boxes_placed_directly, 0);
}

/// The `ROWS` page laid out, and its rows' slots.
fn rows_page() -> (crate::document::Document, Vec<usize>) {
    use crate::layout::lane_page::{element, page};
    let mut rows = Vec::new();
    let doc = page(ROWS, |doc, body| {
        for _ in 0..3 {
            let row = element(doc, body, "row", None);
            element(doc, row, "a", Some("Refunded"));
            element(doc, row, "b", Some("1,204"));
            rows.push(row);
        }
    });
    let slots = rows
        .iter()
        .map(|&row| doc.boxes.slot_of(row).expect("a box"))
        .collect();
    (doc, slots)
}

/// `doc`'s boxes laid out again by `lay_out` from empty caches, lanes
/// on where `lanes`; what the layout did.
fn lay_out_afresh(doc: &mut crate::document::Document, lanes: bool) -> LayoutWork {
    use crate::layout::lane_page::VIEWPORT;
    let mut placed = std::mem::take(&mut doc.boxes.placed);
    for at in 0..placed.boxes.len() {
        let node = &mut placed.boxes[at];
        node.clear_answers();
        (node.layout, node.asked) = (taffy::Layout::new(), asked::Asks::default());
    }
    let settling = Settling {
        changed: Vec::new(),
        built: Vec::new(),
        lanes,
    };
    let kept = doc.kept.as_ref().expect("updated");
    let size = (VIEWPORT.width, VIEWPORT.height);
    let texts = (&mut doc.fonts, &mut doc.texts);
    lay_out(
        placed,
        texts,
        VIEWPORT.scale,
        size,
        &kept.calcs,
        settling,
        None,
    )
    .unwrap_or_else(|failed| panic!("refused: {}", failed.0))
    .1
}
