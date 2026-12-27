//! What two boxes must have the same for one to take the other's layout,
//! and what keeps a subtree from being shared.

use taffy::prelude::percent;
use vapors_dom::NodeId;
use vapors_text::FontSystem;

use super::super::Alike;
use super::{CSS, ROW, forty_more, list_of, pill};
use crate::document::Document;
use crate::layout::boxes::{Content, LayoutBox};
use crate::layout::lane_page::{VIEWPORT, element, page};
use crate::layout::tree::BoxTree;
use crate::layout::{LaneCounts, Written};

/// What layout reads from a box, or what says its answers are not all in
/// the box, by name, and how to make it differ.
type Field = (&'static str, fn(&mut LayoutBox));
const READ: [Field; 6] = [
    ("style", |node| {
        std::rc::Rc::make_mut(&mut node.style).flex_grow += 1.0;
    }),
    ("natural size", |node| node.natural = Some([3.0, 4.0])),
    ("fixed text", |node| node.fixed_text = true),
    ("baseline row", |node| node.baseline_row_site = true),
    ("asks unrecorded", |node| node.asked_overflowed = true),
    ("content", |node| node.content = Content::Vacant),
];

#[test]
fn a_box_answers_as_another_only_when_all_layout_reads_is_the_same() {
    for (field, differ) in READ {
        // Given: two rows alike, laid out
        let mut list = list_of(40, |doc, row, _| pill(doc, row, "pill", "Refunded"));
        let slots = [0, 1].map(|at| list.doc.boxes.slot_of(list.pills[at]).expect("a box"));
        on_tree(&mut list.doc, |tree| {
            assert!(tree.answers_as(slots[0], slots[1]));

            // When
            differ(&mut tree.boxes[slots[0]]);

            // Then
            assert!(!tree.answers_as(slots[0], slots[1]), "{field}");
        });
    }
}

/// Each height of a box's own that its parent's can decide.
const HEIGHTS: [Field; 3] = [
    ("height", |node| {
        std::rc::Rc::make_mut(&mut node.style).size.height = percent(0.5);
    }),
    ("min-height", |node| {
        std::rc::Rc::make_mut(&mut node.style).min_size.height = percent(0.5);
    }),
    ("max-height", |node| {
        std::rc::Rc::make_mut(&mut node.style).max_size.height = percent(0.5);
    }),
];

#[test]
fn boxes_with_the_same_percentage_height_do_not_answer_as_each_other() {
    for (field, set) in HEIGHTS {
        // Given: two rows alike, laid out
        let mut list = list_of(40, |doc, row, _| pill(doc, row, "pill", "Refunded"));
        let slots = [0, 1].map(|at| list.doc.boxes.slot_of(list.pills[at]).expect("a box"));
        on_tree(&mut list.doc, |tree| {
            // When: both are given the same percentage
            for slot in slots {
                set(&mut tree.boxes[slot]);
            }

            // Then
            assert!(!tree.answers_as(slots[0], slots[1]), "{field}");
        });
    }
}

/// `ask` run on the box tree `doc` laid out.
pub(super) fn on_tree(doc: &mut Document, ask: impl FnOnce(&mut BoxTree<'_>)) {
    let kept = doc.kept.as_ref().expect("updated");
    let placed = std::mem::take(&mut doc.boxes.placed);
    let mut lanes = placed.lanes.borrow_mut();
    ask(&mut BoxTree {
        boxes: placed.boxes,
        fonts: &mut doc.fonts,
        cache: &mut doc.texts,
        scale: VIEWPORT.scale,
        calcs: &kept.calcs,
        written: Written::default(),
        calls: 0,
        disowned: 0,
        lanes: &mut lanes,
        lanes_enabled: true,
        stale: rustc_hash::FxHashSet::default(),
        lane_counts: LaneCounts::default(),
        asides: crate::layout::lane_aside::Asides::default(),
        under_many: 0,
        alike: Alike::default(),
        shells: crate::layout::block_shell::Shells::default(),
        regions: None,
        row_programs: false,
    });
}

#[test]
fn texts_of_one_shape_and_two_styles_are_laid_out_each_by_its_own() {
    // Given: the same boxes and text, one row in two in a larger font,
    // which only the run's style says
    let list = list_of(40, |doc, row, at| {
        let cell = element(doc, row, "cell", None);
        element(doc, cell, ["plain", "large"][at % 2], Some("Refunded"))
    });

    // Then
    assert!(list.pill(1).width > list.pill(0).width);
    assert_eq!(list.pill(39).width, list.pill(1).width);
    assert_eq!(list.pill(38).width, list.pill(0).width);
}

#[test]
fn blocks_that_hold_lanes_are_each_laid_out() {
    // Given, When: rows of two texts, each row a lane of its own
    let twice = |doc: &mut Document, row: NodeId, _: usize| {
        element(doc, row, "spot", Some("one"));
        element(doc, row, "spot", Some("two"))
    };

    // Then: the second text is below the first in every row
    let list = list_of(40, twice);
    for row in 0..40u8 {
        let down = f32::from(row) * 52.0 + 8.0;
        assert_eq!(list.pill(usize::from(row)).y, down, "row {row}");
    }
    assert!(forty_more(twice) >= 40);
}

#[test]
fn a_box_records_only_asks_made_in_the_context_it_is_in() {
    // Given: the same holder in a flex row and in a block row by turns
    let list = list_of(40, |doc, row, at| {
        let outer = element(doc, row, ["bare", "line"][at % 2], None);
        let holder = element(doc, outer, "holder", None);
        element(doc, holder, "spot", None);
        holder
    });

    // Then: a holder in a flex row was never asked as a block's child is,
    // nor the other way
    for (at, holder) in list.pills.iter().enumerate() {
        let slot = list.doc.boxes.slot_of(*holder).expect("a box");
        let asked = &list.doc.boxes.placed.boxes[slot].asked;
        assert_ne!(asked.len(), 0, "row {at}");
        assert!(
            asked.iter().all(|ask| ask.in_block == (at % 2 == 0)),
            "row {at}"
        );
    }
}

#[test]
fn a_box_outside_a_framed_list_keeps_its_lane_where_one_in_it_is_alike() {
    // Given, When: 32 rows, each holding a block of one spot, and after
    // the list one more row, under body
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let list = element(&mut doc, body, "list", None);
    let holder_in = |doc: &mut Document, parent: NodeId| {
        let holder = element(doc, parent, "holder", None);
        element(doc, holder, "spot", None);
        holder
    };
    let rows: Vec<NodeId> = (0..32)
        .map(|_| {
            let row = element(&mut doc, list, "row", None);
            holder_in(&mut doc, row)
        })
        .collect();
    let after = element(&mut doc, body, "row", None);
    let outside = holder_in(&mut doc, after);
    doc.add_stylesheet("page.css", CSS).expect("parses");
    doc.update(VIEWPORT).expect("updates");

    // Then: the one outside holds a lane of its own, and the rows' hold
    // none (`lane_lone.rs`)
    let lanes = doc.boxes.placed.lanes.borrow();
    let holds = |node: NodeId| {
        let slot = doc.boxes.slot_of(node).expect("a box");
        lanes.block.contains_key(&slot)
    };
    assert!(holds(outside));
    assert!(!rows.into_iter().any(holds));
}

#[test]
fn the_debug_check_s_layout_shares_nothing() {
    // Given, When: rows alike laid out as the check's fresh layout is,
    // with no lanes
    let alike = |rows: usize| {
        page(CSS, |doc, body| {
            for _ in 0..rows {
                let row = element(doc, body, "row", None);
                pill(doc, row, "pill", "Refunded");
            }
        })
        .boxes_laid_out()
    };

    // Then: every row's boxes were laid out
    assert!(alike(80) - alike(40) >= 40 * ROW);
}

/// A `.half` of four 25 px cells, half as high as what holds it, in as
/// many columns as that height needs.
const HALVES: &str = "body { margin: 0; } .low { height: 120px; } .high { height: 240px; } \
     .line { display: flex; } .between { width: 100px; } \
     .half { display: flex; flex-direction: column; flex-wrap: wrap; \
             width: max-content; height: 50%; } \
     .cell { width: 20px; height: 25px; }";

/// The width of a `.half` in `low`, and of one in `high` laid out after
/// it; `nested` puts a block between each and its holder.
fn half_widths([low, high]: [&str; 2], nested: bool) -> [f32; 2] {
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let halves = [low, high].map(|class| {
        let holder = element(&mut doc, body, class, None);
        let around = if nested {
            element(&mut doc, holder, "between", None)
        } else {
            holder
        };
        let half = element(&mut doc, around, "half", None);
        for _ in 0..4 {
            element(&mut doc, half, "cell", None);
        }
        half
    });
    doc.add_stylesheet("page.css", HALVES).expect("parses");
    doc.update(VIEWPORT).expect("updates");
    let painted = doc.painted.as_ref().expect("painted");
    halves.map(|half| painted.border_box(half).expect("a box").width)
}

#[test]
fn a_box_half_as_high_as_its_parent_is_laid_out_for_its_own_parent() {
    // Given, When, Then: 60 px holds two cells a column, 120 px all four
    assert_eq!(half_widths(["low", "high"], false), [40.0, 20.0]);
}

#[test]
fn a_box_holding_one_half_as_high_is_laid_out_for_its_own_parent() {
    // Given: the block between, 100 px wide, is stretched to its holder's
    // height, so the two blocks are alike and laid out at two heights
    assert_eq!(half_widths(["low line", "high line"], true), [40.0, 20.0]);
}
