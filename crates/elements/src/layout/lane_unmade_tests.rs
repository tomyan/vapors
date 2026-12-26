//! A container with no lane whose first child is out of flow is declined
//! before a lane is made for it; every other ask makes, fills and drops
//! its lane as before.

use taffy::{BlockFormattingContext, LayoutInput, NodeId, RunMode, Size};
use vapors_text::FontSystem;

use super::lanes_made;
use crate::document::Document;
use crate::lane_decline::LaneDecline;
use crate::layout::lane_page::{VIEWPORT, element};
use crate::layout::tree::BoxTree;
use crate::layout::{LaneCounts, Written};

const BOX: &str = "body { margin: 0; } .box { position: relative; height: 50px; } \
                   .abs { position: absolute; top: 0; left: 0; width: 10px; height: 10px; } \
                   .row { height: 20px; flex-shrink: 0; }";
const COLUMN: &str = ".box { display: flex; flex-direction: column; }";
const LIST: &str = "body { margin: 0; display: flex; flex-direction: column; height: 200px; } \
                    .list { flex-shrink: 0; } .row { height: 20px; flex-shrink: 0; }";
const READING_LIST: &str = "body { margin: 0; display: flex; flex-direction: column; height: 200px; } \
     .list { display: flex; flex-direction: column; height: 100px; flex-shrink: 0; } \
     .row { min-height: 10%; flex-shrink: 0; }";

/// A `container` under body holding a div of each of `children`'s
/// classes, styled by `css`, laid out once with its lanes.
fn laid_out(css: &str, container: &str, children: &[&str]) -> Document {
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let parent = element(&mut doc, body, container, None);
    for class in children {
        element(&mut doc, parent, class, None);
    }
    doc.add_stylesheet("page.css", css).expect("parses");
    doc.update(VIEWPORT).expect("updates");
    doc
}

/// `ask` run on the box tree `doc` laid out, its lanes on, with the
/// slot of the one box holding `children` children.
fn asked(doc: &mut Document, children: usize, ask: impl FnOnce(&mut BoxTree<'_>, usize)) {
    let kept = doc.kept.as_ref().expect("updated");
    let placed = std::mem::take(&mut doc.boxes.placed);
    let mut lanes = placed.lanes.borrow_mut();
    let holding = |slot: &usize| placed.boxes[*slot].children.len() == children;
    let found: Vec<usize> = (0..placed.boxes.len()).filter(holding).collect();
    assert_eq!(found.len(), 1, "one box holds {children} children");
    let mut tree = BoxTree {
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
        alike: crate::layout::alike::Alike::default(),
        shells: crate::layout::block_shell::Shells::default(),
        regions: None,
        row_programs: false,
    };
    ask(&mut tree, found[0]);
}

/// The block container in `slot` asked `input` as its parent asked it.
fn ask_block(tree: &mut BoxTree<'_>, slot: usize, input: LayoutInput, in_block: bool) {
    if !in_block {
        tree.lane_or_block(NodeId::from(slot), input, None);
        return;
    }
    let mut formatting = BlockFormattingContext::new();
    let mut root = formatting.root_block_context();
    let mut context = root.sub_context(0.0, [0.0, 0.0]);
    tree.lane_or_block(NodeId::from(slot), input, Some(&mut context));
}

/// Every ask the container in `slot` was asked at its layout, asked
/// again with the lanes on; how many lanes that made.
fn asked_again(tree: &mut BoxTree<'_>, slot: usize, flex: bool) -> usize {
    let before = lanes_made();
    for ask in tree.boxes[slot].asked.clone().iter() {
        if flex {
            tree.lane_or_flex(NodeId::from(slot), ask.input);
        } else {
            ask_block(tree, slot, ask.input, ask.in_block);
        }
    }
    lanes_made() - before
}

#[test]
fn a_container_whose_first_child_is_out_of_flow_is_declined_with_no_lane_made() {
    for (css, flex) in [(BOX.to_string(), false), (format!("{BOX} {COLUMN}"), true)] {
        // Given: a container with no lane, its first child absolute
        let mut doc = laid_out(&css, "box", &["abs", "row", "row"]);

        asked(&mut doc, 3, |tree, container| {
            // When
            let made = asked_again(tree, container, flex);

            // Then: declined for that child as before, with no lane made
            // and no child asked by one
            let counts = tree.lane_counts;
            assert_eq!(made, 0, "flex {flex}: lanes were made");
            assert!(counts.declined > 0, "flex {flex}: nothing declined");
            assert_eq!(counts.decline, Some(LaneDecline::OutOfFlowChild));
            assert_eq!((counts.lanes, counts.children_asked), (0, 0));
            let block = tree.lanes.block.contains_key(&container);
            assert!(!block && !tree.lanes.flex.contains_key(&container));
        });
    }
}

#[test]
fn a_container_whose_later_child_is_out_of_flow_asks_the_children_before_it_first() {
    for (css, flex) in [(BOX.to_string(), false), (format!("{BOX} {COLUMN}"), true)] {
        // Given: a container with no lane, its second child absolute
        let mut doc = laid_out(&css, "box", &["row", "abs", "row"]);

        asked(&mut doc, 3, |tree, container| {
            // When
            let made = asked_again(tree, container, flex);

            // Then: each declined ask made a lane and asked the first
            // child with it, as before
            let counts = tree.lane_counts;
            assert!(counts.declined > 0, "flex {flex}: nothing declined");
            assert_eq!(counts.decline, Some(LaneDecline::OutOfFlowChild));
            assert_eq!(made, counts.declined, "flex {flex}: lanes made");
            assert_eq!(counts.children_asked, counts.declined, "flex {flex}");
        });
    }
}

#[test]
fn a_held_lane_whose_first_child_goes_out_of_flow_is_dropped_and_its_starts_put_back() {
    // Given: a list its lane wrote, and each row where Taffy puts it
    let rows = ["row"; 40];
    let mut doc = laid_out(LIST, "list", &rows);

    asked(&mut doc, 40, |tree, list| {
        let rows = tree.boxes[list].children.clone();
        let taffy = |tree: &BoxTree<'_>, row: usize| {
            tree.lanes.taffy_location(row, &tree.boxes[row].layout)
        };
        let before: Vec<_> = rows.iter().map(|&row| taffy(tree, row)).collect();
        let changes = tree.lanes.changes;
        let mut laid = tree.boxes[list].asked.iter().copied();
        let layout = laid
            .rfind(|ask| ask.input.run_mode == RunMode::PerformLayout)
            .expect("the list was laid out");

        // When: its first row taken out of flow, and the list asked its
        // height at the width it was laid out at
        std::rc::Rc::make_mut(&mut tree.boxes[rows[0]].style).position = taffy::Position::Absolute;
        tree.stale.insert(rows[0]);
        let width = layout.input.known_dimensions.width;
        let query = LayoutInput {
            run_mode: RunMode::ComputeSize,
            known_dimensions: Size {
                width,
                height: None,
            },
            ..layout.input
        };
        ask_block(tree, list, query, layout.in_block);

        // Then: the held lane is dropped as a change, and every other
        // row holds where Taffy put it
        assert_eq!(tree.lane_counts.decline, Some(LaneDecline::OutOfFlowChild));
        assert!(!tree.lanes.block.contains_key(&list), "the lane was kept");
        assert_eq!(tree.lanes.changes, changes + 1, "the drop is a change");
        assert!(before[39].y > 0.0, "the rows had starts");
        for (&row, location) in rows.iter().zip(&before).skip(1) {
            assert_eq!(tree.boxes[row].layout.location, *location, "row {row}");
        }
    });
}

#[test]
fn a_lane_kept_aside_is_still_taken_when_the_first_child_is_out_of_flow() {
    // Given: a list whose content-size query was answered by a lane
    // made aside, which is kept; then its own lane gone
    let rows = ["row"; 50];
    let mut doc = laid_out(READING_LIST, "list", &rows);

    asked(&mut doc, 50, |tree, list| {
        let asks = tree.boxes[list].asked.iter().map(|ask| ask.input);
        let query = asks
            .filter(|input| input.run_mode == RunMode::ComputeSize)
            .find(|input| input.known_dimensions.height.is_none())
            .expect("the column asks the list its content size");
        tree.lane_or_flex(NodeId::from(list), query);
        assert!(tree.asides.flex.contains_key(&list), "no lane kept aside");
        tree.lanes.remove(list, &mut tree.boxes);

        // When: its first row taken out of flow, and the query again
        let first = tree.boxes[list].children[0];
        std::rc::Rc::make_mut(&mut tree.boxes[first].style).position = taffy::Position::Absolute;
        tree.stale.insert(first);
        tree.lane_or_flex(NodeId::from(list), query);

        // Then: declined, and the lane kept aside, which held that row
        // in flow, is gone as before
        assert_eq!(tree.lane_counts.decline, Some(LaneDecline::OutOfFlowChild));
        assert!(!tree.asides.flex.contains_key(&list), "the aside was kept");
    });
}
