//! A compact row's member that paints far past its row: a row far
//! outside the list's view is left unpainted (`paint_skip.rs`) only
//! when nothing it paints can reach the view, and a compact row's part
//! holds its members' paint and hits.

use vapors_dom::{CompiledSheet, Dom, NodeId};
use vapors_scene::{Item, Rect};
use vapors_text::FontSystem;

use super::{PAGE, ROWS, SCOPE, TEMPLATE, VIEWPORT, div, record};
use crate::document::Document;

const FIX: &str = "a box left unpainted must paint nothing past half the view, its compact members' shadows and \
    places counted (paint_skip_reach.rs paints_within); reproduce: \
    cargo nextest run -p vapors-elements member_reach_tests";

/// The rows' sheet, `cell` the member cell's declarations: placed so
/// that the last rows' cells, or what they cast, fall in the view.
fn keyed(cell: &str) -> String {
    format!(
        ".frow {{ position: relative; height: 40px; box-sizing: border-box; border-bottom: 1px solid #ccc; }} \
         .fname {{ position: absolute; top: 0; left: 4px; height: 20px; font-size: 12px; }} \
         .fcell {{ position: absolute; left: 150px; width: 10px; height: 10px; background-color: rgb(1 2 3); {cell} }} \
         .frow.clip {{ overflow: hidden; }}"
    )
}

/// The rows mounted before the first paint; the rest are mounted after
/// it, so those far from the view may be left unpainted.
const FIRST: usize = 10;

fn mounted(doc: &mut Document, list: NodeId, indexes: std::ops::Range<usize>) -> Vec<NodeId> {
    let rows = indexes.map(|index| {
        let root = doc.mount_instance(&TEMPLATE, record(index));
        doc.append(list, root);
        root
    });
    rows.collect()
}

/// The list, its rows compact when `compact`, painted with the first
/// rows and updated again with the rest, nothing deferred so the far
/// rows are built.
fn page(cell: &str, compact: bool) -> (Document, Vec<NodeId>) {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.compact_for_tests(compact);
    doc.defer_rows(false);
    doc.add_style(CompiledSheet::for_tests(SCOPE, &keyed(cell)));
    let body = doc.body();
    let scroller = div(&mut doc, body, "scroller");
    let list = div(&mut doc, scroller, "list");
    let mut rows = mounted(&mut doc, list, 0..FIRST);
    doc.add_stylesheet("page.css", PAGE).expect("parses");
    doc.update(VIEWPORT).expect("updates");
    rows.extend(mounted(&mut doc, list, FIRST..ROWS));
    doc.update(VIEWPORT).expect("updates");
    let compact_rows = doc.compact_root_ids().len();
    assert_eq!(
        compact_rows,
        if compact { ROWS } else { 0 },
        "rows mounted as asked; {FIX}"
    );
    (doc, rows)
}

/// The scroller's view, device pixels at scale 1: the body's 8 px
/// margin, then 220 px.
const VIEW: Rect = Rect {
    left: 8.0,
    top: 8.0,
    right: 392.0,
    bottom: 228.0,
};

fn meets(rect: Rect) -> bool {
    rect.left < VIEW.right
        && rect.right > VIEW.left
        && rect.top < VIEW.bottom
        && rect.bottom > VIEW.top
}

/// The fills and shadows `doc` paints in the view, in a set's order.
fn fills_in_view(doc: &Document) -> Vec<String> {
    let painted = doc.painted().expect("painted");
    let mut items: Vec<String> = painted
        .scene()
        .items()
        .filter(|(item, _)| match item {
            Item::Quad(quad) => meets(quad.rect),
            Item::Shadow(shadow) => meets(shadow.rect),
            _ => false,
        })
        .map(|(item, _)| format!("{item:?}"))
        .collect();
    items.sort();
    items
}

/// The row and member index under `point`, as `doc`'s hit finds it.
fn hit_at(doc: &Document, rows: &[NodeId], point: [f32; 2]) -> Option<(usize, usize)> {
    let node = doc.painted().expect("painted").hit(point)?;
    rows.iter().enumerate().find_map(|(index, &row)| {
        let member = doc.children(row).iter().position(|&child| child == node);
        member.map(|member| (index, member))
    })
}

/// The last row's cell is 2360 + `top` px down the list: 185 here,
/// 193 on the page.
const FAR_TOP: &str = "top: -2175px;";

/// Whether `row`'s box was left unpainted by `doc`'s last paint.
fn left_unpainted(doc: &Document, row: NodeId) -> bool {
    let slot = doc.boxes.slot_of(row).expect("a box");
    doc.painted().expect("painted").unpainted.holds(slot)
}

#[test]
fn a_far_compact_row_whose_members_paint_within_it_is_left_unpainted() {
    // Given / When: cells inside their rows
    let (compact, rows) = page("top: 25px;", true);

    // Then: the far rows are still left unpainted
    assert!(
        left_unpainted(&compact, rows[ROWS - 1]),
        "the last row is left unpainted; {FIX}"
    );
}

/// A cell placed this far up is in the view only from a far row, where
/// rows of nodes and compact rows paint it alike. Neither page leaves the
/// last row unpainted: a row is near when its box or its layout overflow
/// meets the view (`layout/lane.rs` `children_between`, the bounds
/// `layout/lane_tree_shape.rs` collects by), and the placed cell is the
/// row's overflow. A shadow is not, which is why the shadow case reaches
/// the skip.
#[test]
fn a_far_compact_rows_member_placed_in_the_view_is_painted_and_hit_as_rows_of_nodes() {
    // Given / When
    let (nodes, node_rows) = page(FAR_TOP, false);
    let (compact, compact_rows) = page(FAR_TOP, true);

    // Then: the last row's cell is in the view on both pages
    let point = [163.0, 197.0];
    let hit = hit_at(&nodes, &node_rows, point);
    assert_eq!(
        hit,
        Some((ROWS - 1, 1)),
        "rows of nodes hit the last row's cell; {FIX}"
    );
    assert_eq!(hit_at(&compact, &compact_rows, point), hit, "{FIX}");
    assert_eq!(fills_in_view(&compact), fills_in_view(&nodes), "{FIX}");
}

#[test]
fn a_far_compact_rows_member_shadow_cast_into_the_view_is_painted_as_rows_of_nodes() {
    // Given / When: each cell casts a shadow 2200 px up, the last rows'
    // into the view, which rows of nodes paint
    let shadow = "top: 25px; box-shadow: 0 -2200px 0 0 rgb(200 10 10);";
    let (nodes, _) = page(shadow, false);
    let (compact, _) = page(shadow, true);

    // Then
    let in_view = fills_in_view(&nodes);
    assert!(
        in_view.iter().any(|item| item.starts_with("Shadow")),
        "rows of nodes paint a shadow in view; {FIX}"
    );
    assert_eq!(fills_in_view(&compact), in_view, "{FIX}");
}
