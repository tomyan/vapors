//! Region members with rounded corners (E750): a root holding them
//! stands as a region, and the page draws, places and hits as with
//! regions off. A member's own hit holds a point only inside its rounded
//! border box (`kept_hits_query.rs`), each member by its own shape though
//! every member's hit is at the root's paint label. What is refused is
//! in `region_rounded_refused_tests.rs`.

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use super::compose_tests::assert_points_composed_as_ordinary;
use crate::document::Document;
use crate::layout::lane_page::element;
use crate::layout::region::parity::assert_as_off;
use crate::update::Viewport;

/// Where a failure here points, and how to rerun it.
pub(super) const FIX: &str = "a region member may have rounded corners: its fill is drawn with them (region_paint.rs) and its hit \
    is cut to them (kept_hits_query.rs `in_own_shape`); reproduce: cargo nextest run -p vapors-elements \
    layout::region::rounded_tests";

pub(super) const VIEWPORT: Viewport = Viewport {
    width: 400.0,
    height: 200.0,
    scale: 1.0,
};

/// Rows of one absolute flex cell holding two pills, as a list row's
/// status cell holds one: each pill a flex item 22 px high with 11 px
/// corners, a fill, and the pointer. The spacer above them moves them.
const CSS: &str = "body { margin: 0 } .spacer { height: 0 } .down { height: 7px } \
    .row { position: relative; height: 52px } \
    .cell { position: absolute; top: 0; left: 8px; height: 51px; display: flex; align-items: center; gap: 6px; \
        font-size: 12px; background-color: #eef } \
    .pill { height: 22px; padding: 0 10px; border-radius: 11px; display: flex; align-items: center; \
        background-color: #446; cursor: pointer } \
    .big { font-size: 17px } .shadow { box-shadow: 0 0 2px red } .outline { outline: 1px solid red } \
    .round { border-radius: 6px } .avatar { width: 28px; justify-content: center } \
    .blockcell { display: block }";

pub(super) struct Page {
    pub(super) doc: Document,
    spacer: NodeId,
    /// The first row's cell and its two pills.
    pub(super) cell: NodeId,
    pub(super) pills: [NodeId; 2],
}

/// Two rows, regions off or on, not yet updated.
pub(super) fn page(regions_off: bool) -> Page {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.boxes.regions_off = regions_off;
    let body = doc.body();
    let spacer = element(&mut doc, body, "spacer", None);
    let mut first = None;
    for at in 0..2 {
        let row = element(&mut doc, body, "row", None);
        let cell = element(&mut doc, row, "cell", None);
        let hint = doc.arena.get_mut(cell, "hint").element_mut();
        hint.expect("an element").region_hint = true;
        let pills = ["Shipped", "Late"].map(|text| {
            let text = format!("{text} {at}");
            element(&mut doc, cell, "pill", Some(&text))
        });
        first.get_or_insert((cell, pills));
    }
    doc.add_stylesheet("page.css", CSS).expect("parses");
    let (cell, pills) = first.expect("two rows");
    Page {
        doc,
        spacer,
        cell,
        pills,
    }
}

/// The page with regions off and on, each updated.
pub(super) fn pages() -> [Page; 2] {
    [true, false].map(|off| {
        let mut page = page(off);
        page.doc.update(VIEWPORT).expect("updates");
        page
    })
}

/// `write` applied to both pages, each updated, then held alike; every
/// cell still stands as a region.
fn both(pages: &mut [Page; 2], case: &str, write: impl Fn(&mut Page)) {
    for page in pages.iter_mut() {
        write(page);
        page.doc.update(VIEWPORT).expect("updates");
    }
    let [off, on] = pages;
    assert_as_off(&off.doc, &on.doc, &format!("{case}; {FIX}"));
    let records = on.doc.boxes.regions.records().count();
    assert_eq!(records, 2, "{case}: each cell stands as a region; {FIX}");
}

/// A point just inside each corner of `node`'s border box, where its
/// 11 px corners cut it off, then its centre.
fn corners_and_centre(doc: &Document, node: NodeId) -> ([[f32; 2]; 4], [f32; 2]) {
    let rect = doc.painted().expect("painted").border_box(node);
    let rect = rect.expect("a border box");
    let (right, bottom) = (rect.x + rect.width - 1.0, rect.y + rect.height - 1.0);
    let corners = [
        [rect.x + 0.5, rect.y + 0.5],
        [right, rect.y + 0.5],
        [rect.x + 0.5, bottom],
        [right, bottom],
    ];
    let centre = [rect.x + rect.width / 2.0, rect.y + rect.height / 2.0];
    (corners, centre)
}

/// Each pill's centre hits the pill and each of its cut corners the cell.
fn assert_corners_miss(page: &Page, case: &str) {
    let painted = page.doc.painted().expect("painted");
    for pill in page.pills {
        let (corners, centre) = corners_and_centre(&page.doc, pill);
        assert_eq!(painted.hit(centre), Some(pill), "{case}: centre; {FIX}");
        for corner in corners {
            let hit = painted.hit(corner);
            assert_eq!(hit, Some(page.cell), "{case}: corner {corner:?}; {FIX}");
        }
    }
}

#[test]
fn a_cell_of_rounded_members_stands_as_a_region_and_shows_as_with_regions_off() {
    // Given
    let mut pages = pages();

    // When, Then: items drawn (the rounded fills among them), positions
    // and the hit at each pixel centre are those of regions off
    both(&mut pages, "the first update", |_| {});
    let rounded = crate::layout::region::parity::drawn(&pages[1].doc);
    let rounded = rounded.iter().filter(|item| item.contains("radii: [11.0"));
    assert_eq!(rounded.count(), 4, "four rounded fills drawn; {FIX}");
}

#[test]
fn each_rounded_member_misses_at_its_own_cut_corners_at_the_roots_label() {
    // Given
    let mut pages = pages();
    both(&mut pages, "the first update", |_| {});

    // When, Then: two members' hits share the root's label, each cut by
    // its own shape
    assert_corners_miss(&pages[0], "regions off");
    assert_corners_miss(&pages[1], "regions on");
}

#[test]
fn width_font_text_and_corner_changes_leave_the_page_as_with_regions_off() {
    // Given
    let mut pages = pages();

    // When, Then
    both(&mut pages, "a longer text", |page| {
        let text = page.doc.children(page.pills[0])[0];
        page.doc.set_text(text, "Awaiting payment");
    });
    assert_corners_miss(&pages[1], "a longer text");
    both(&mut pages, "a larger font", |page| {
        page.doc.set_attribute(page.pills[1], "class", "pill big");
    });
    assert_corners_miss(&pages[1], "a larger font");
    both(&mut pages, "smaller corners", |page| {
        page.doc.set_attribute(page.pills[1], "class", "pill round");
    });
    both(&mut pages, "the first corners again", |page| {
        page.doc.set_attribute(page.pills[1], "class", "pill");
    });
    assert_corners_miss(&pages[1], "the first corners again");
}

#[test]
fn a_moved_root_keeps_each_members_cut_corners() {
    // Given
    let mut pages = pages();
    both(&mut pages, "the first update", |_| {});

    // When: the rows move down by whole pixels, which shifts the kept
    // paint of each cell (kept_region_shift.rs)
    both(&mut pages, "moved 7 px down", |page| {
        page.doc.set_attribute(page.spacer, "class", "spacer down");
    });

    // Then: four kept parts shift, the two rows' and the two cells' (a
    // cell painted again would leave two), and the cells' eight member
    // boxes, painted again with regions off, are not; each corner
    // still misses
    let [off, on] = [0, 1].map(|at| pages[at].doc.update_counts());
    assert_eq!(on.boxes_shifted, 4, "{on:?}; {FIX}");
    assert_eq!(on.boxes_painted + 8, off.boxes_painted, "{on:?}; {FIX}");
    assert_corners_miss(&pages[1], "moved 7 px down");
}

#[test]
fn an_edit_of_a_rounded_member_damages_its_border_box() {
    // Given
    let mut pages = pages();
    both(&mut pages, "the first update", |_| {});
    let page = &mut pages[1];
    let drawn = page.doc.painted().expect("painted").revision();
    let before = page
        .doc
        .painted()
        .expect("painted")
        .border_box(page.pills[0]);
    let before = before.expect("a border box");

    // When
    let text = page.doc.children(page.pills[0])[0];
    page.doc.set_text(text, "Refunded");
    page.doc.update(VIEWPORT).expect("updates");

    // Then: the damage covers the pill's old border box
    let painted = page.doc.painted().expect("painted");
    let damage = painted.damage_since(drawn).expect("known damage");
    let covers = |rect: &vapors_scene::Rect| {
        rect.left <= before.x
            && rect.top <= before.y
            && rect.right >= before.x + before.width
            && rect.bottom >= before.y + before.height
    };
    assert!(
        damage.iter().any(covers),
        "{damage:?} over {before:?}; {FIX}"
    );
}

#[test]
fn the_composed_region_hit_cuts_each_members_corners() {
    // Given: the regions-off page, its region composed into the ordinary
    // lookup as the record check composes it (kept_hits_region.rs)
    let pages = pages();
    let page = &pages[0];

    // When, Then
    for pill in page.pills {
        let (corners, centre) = corners_and_centre(&page.doc, pill);
        let points = [&corners[..], &[centre]].concat();
        assert_points_composed_as_ordinary(&page.doc, page.cell, &points, "a pill");
    }
}
