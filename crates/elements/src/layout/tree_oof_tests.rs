//! Absolute boxes placed directly are placed as Taffy's out-of-flow
//! pass places them: every box's layout, the asks each box was asked,
//! the container's hoisted list, and the candidates and overflow it
//! passes on, the same values, over a table of styles. A style outside
//! the simple case falls back to Taffy, and the table holds both.

use taffy::{
    AvailableSpace, Layout, LayoutInput, Line, NodeId, OofCandidates, Rect, RequestedAxis, RunMode,
    Size, SizingMode, compute_oof_layout,
};

use crate::document::Document;
use crate::layout::alike::Alike;
use crate::layout::asked::Asks;
use crate::layout::lane_page::{VIEWPORT, element, page};
use crate::layout::tree::BoxTree;
use crate::layout::{LaneCounts, Written};

/// The holder every case's boxes are placed in: its left border and
/// padding move the area its boxes are placed against off its corner.
const HOLDER: &str = ".holder { position: relative; width: 240px; height: 90px; \
    border-left: 3px solid; padding: 2px 4px; }\n\
    .plain { position: absolute; left: 5px; top: 7px; }\n\
    .inner { position: absolute; left: 400px; top: 300px; width: 10px; height: 10px; }\n";

/// A `.case` style, and whether its box is placed directly.
const CASES: [(&str, bool); 23] = [
    ("left: 10px; top: 4px;", true),
    ("left: 10px; top: 4px; width: 50px; height: 20px;", true),
    ("left: 0.5px; top: 3.25px; width: 33.3px;", true),
    (
        "left: 10px; top: 4px; margin: 1px 2px 3px 4px; padding: 1px 3px; border: 2px solid;",
        true,
    ),
    (
        "left: 1px; top: 2px; width: 50px; padding: 5px; border: 1px solid; box-sizing: content-box;",
        true,
    ),
    (
        "left: 1px; top: 2px; width: 2px; height: 1px; padding: 5px; border: 1px solid;",
        true,
    ),
    ("left: -20px; top: -5px;", true),
    ("left: 300px; top: 200px;", true),
    ("left: 300px; top: 200px; margin: -10px;", true),
    (
        "left: 10px; top: 4px; height: 10px; overflow: scroll;",
        true,
    ),
    (
        "left: 10px; top: 4px; height: 10px; overflow: hidden;",
        true,
    ),
    ("left: 10px; top: 4px; width: 0; height: 0;", true),
    (
        "left: 10px; top: 4px; display: flex; align-items: center; height: 51px;",
        true,
    ),
    ("right: 10px; top: 4px;", false),
    ("left: 10px; right: 10px; top: 4px;", false),
    ("left: 10px; top: 4px; bottom: 4px;", false),
    ("left: 10%; top: 4px;", false),
    ("left: calc(10px + 5%); top: 4px;", false),
    ("top: 4px;", false),
    ("left: 10px; top: 4px; margin-left: auto;", false),
    ("left: 10px; top: 4px; min-width: 100px;", false),
    ("left: 10px; top: 4px; max-height: 5px;", false),
    ("left: 10px; top: 4px; width: 50%;", false),
];

#[test]
fn a_box_placed_directly_is_placed_as_taffy_places_it() {
    for (style, direct) in CASES {
        // Given, When
        let by_taffy = placed(
            &format!("{HOLDER}.case {{ position: absolute; {style} }}"),
            false,
        );
        let directly = placed(
            &format!("{HOLDER}.case {{ position: absolute; {style} }}"),
            true,
        );

        // Then
        assert_eq!(directly.direct, direct, "{style}");
        assert!(!by_taffy.direct, "{style}");
        assert_eq!(directly.placing, by_taffy.placing, "{style}");
    }
}

#[test]
fn a_right_to_left_holder_is_placed_by_taffy() {
    // Given: a holder whose style says right to left, which no CSS
    // property sets yet
    let css = format!("{HOLDER}.case {{ position: absolute; left: 1px; top: 2px; }}");
    let rtl = |tree: &mut BoxTree<'_>, [holder, _]: [usize; 2]| {
        style_of(tree, holder).direction = taffy::Direction::Rtl;
    };

    // When
    let directly = placed_with(&css, true, rtl);

    // Then
    assert!(!directly.direct);
    assert_eq!(directly.placing, placed_with(&css, false, rtl).placing);
}

#[test]
fn a_box_with_scroll_bars_is_placed_with_them_as_taffy_places_it() {
    // Given: scroll bars of a width, which no CSS property sets yet
    let css =
        format!("{HOLDER}.case {{ position: absolute; left: 1px; top: 2px; overflow: scroll; }}");
    let wide = |tree: &mut BoxTree<'_>, [_, case]: [usize; 2]| {
        style_of(tree, case).scrollbar_width = 15.0;
    };

    // When
    let directly = placed_with(&css, true, wide);

    // Then
    assert!(directly.direct);
    assert_eq!(directly.placing, placed_with(&css, false, wide).placing);
}

/// What placing the holder's boxes wrote.
#[derive(Debug, PartialEq)]
struct Placing {
    layouts: Vec<Layout>,
    asked: Vec<Asks>,
    hoisted: Vec<usize>,
    passed_on: OofCandidates,
    overflow: Rect<f32>,
}

struct Outcome {
    direct: bool,
    placing: Placing,
}

/// The page styled by `css` laid out, then its holder laid out again
/// from empty caches, its boxes placed directly where `direct` and the
/// direct path takes them, else by Taffy.
fn placed(css: &str, direct: bool) -> Outcome {
    placed_with(css, direct, |_, _| {})
}

/// As `placed`, with the boxes first changed by `restyle`, given the
/// holder's and the case's slots.
fn placed_with(css: &str, direct: bool, restyle: fn(&mut BoxTree<'_>, [usize; 2])) -> Outcome {
    let mut built = None;
    let mut doc = page(css, |doc, body| {
        let node = element(doc, body, "holder", None);
        element(doc, node, "flow", Some("in flow"));
        let case = element(doc, node, "case", Some("Refunded order"));
        element(doc, case, "inner", None);
        element(doc, node, "plain", Some("1,204"));
        built = Some([node, case]);
    });
    let slots = built
        .expect("built")
        .map(|node| doc.boxes.slot_of(node).expect("a box"));
    on_tree(&mut doc, |tree| {
        restyle(tree, slots);
        place_again(tree, slots[0], direct)
    })
}

fn style_of<'a>(tree: &'a mut BoxTree<'_>, slot: usize) -> &'a mut taffy::Style {
    std::rc::Rc::make_mut(&mut tree.boxes[slot].style)
}

fn place_again(tree: &mut BoxTree<'_>, slot: usize, direct: bool) -> Outcome {
    for at in 0..tree.boxes.len() {
        let node = &mut tree.boxes[at];
        node.cache.clear();
        (node.layout, node.asked) = (Layout::new(), Asks::default());
    }
    let id = NodeId::from(slot);
    let mut output = tree.dispatch(id, holder_ask(), None);
    let direct = direct && tree.place_oof_directly(id, &mut output);
    if !direct {
        compute_oof_layout(tree, id, &mut output);
    }
    let boxes = 0..tree.boxes.len();
    let placing = Placing {
        layouts: boxes.clone().map(|at| tree.boxes[at].layout).collect(),
        asked: boxes.map(|at| tree.boxes[at].asked.clone()).collect(),
        hoisted: tree.boxes[slot].hoisted.clone(),
        passed_on: output.oof_candidates,
        overflow: output.scrollable_overflow_rect,
    };
    Outcome { direct, placing }
}

/// The holder's layout ask: its own size, in the viewport.
fn holder_ask() -> LayoutInput {
    let viewport = Size {
        width: VIEWPORT.width,
        height: VIEWPORT.height,
    };
    LayoutInput {
        known_dimensions: Size::NONE,
        known_dimensions_are_definite: Size {
            width: true,
            height: true,
        },
        parent_size: viewport.map(Some),
        available_space: viewport.map(AvailableSpace::Definite),
        sizing_mode: SizingMode::InherentSize,
        axis: RequestedAxis::Both,
        run_mode: RunMode::PerformLayout,
        vertical_margins_are_collapsible: Line::FALSE,
    }
}

/// `ask` run on the box tree of `doc`, laid out, with no lane: the
/// holder is laid out by Taffy's block layout.
fn on_tree<T>(doc: &mut Document, ask: impl FnOnce(&mut BoxTree<'_>) -> T) -> T {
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
        lanes_enabled: false,
        stale: rustc_hash::FxHashSet::default(),
        lane_counts: LaneCounts::default(),
        asides: crate::layout::lane_aside::Asides::default(),
        under_many: 0,
        alike: Alike::default(),
    })
}
