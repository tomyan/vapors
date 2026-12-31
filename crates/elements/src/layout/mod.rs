//! Layout: the box tree laid out by Taffy in CSS pixels, unrounded, and
//! each box's border box in document coordinates.

mod alike;
mod alike_hash;
mod alike_text;
mod alone;
mod asked;
mod baseline_row;
mod block_shell;
mod box_alone;
mod boxes;
mod build_scratch;
mod calcs;
mod child_edits;
mod child_edits_check;
mod field_box;
mod fixed_text;
mod inline;
mod isolated;
mod keep;
mod lane;
mod lane_aside;
mod lane_block;
mod lane_block_answer;
mod lane_block_child;
mod lane_block_child_place;
mod lane_block_container;
mod lane_block_item;
mod lane_block_sizes;
mod lane_block_summary;
mod lane_bounds;
#[cfg(test)]
mod lane_compare;
mod lane_fill;
mod lane_flex;
mod lane_flex_answer;
mod lane_flex_base;
mod lane_flex_child;
mod lane_flex_column;
mod lane_flex_contribution;
mod lane_flex_item;
mod lane_flex_leaf;
mod lane_flex_place;
mod lane_flex_share;
mod lane_flex_sizes;
mod lane_flex_summary;
mod lane_frame;
mod lane_kind;
mod lane_layout;
mod lane_location;
mod lane_lone;
#[cfg(test)]
mod lane_page;
mod lane_refill;
mod lane_set;
mod lane_share;
mod lane_tree;
mod lane_unmade;
mod lane_view;
mod lane_write;
#[cfg(debug_assertions)]
mod lane_written_check;
mod layout_box;
#[cfg(debug_assertions)]
pub(crate) mod layout_check;
mod marks;
mod measure;
mod owners;
mod paint_extras;
mod rebuild;
#[cfg(debug_assertions)]
mod rebuild_check;
mod rebuilt;
pub(crate) mod region;
mod region_eval;
mod region_marks;
mod replaced;
mod reshaped;
mod shared_style;
mod slots;
mod width_free;
mod width_free_answers;
pub(crate) use alone::lay_out_alone;
pub(crate) use boxes::Source;
mod text_cache;
mod text_estimate;
mod text_kept;
mod text_key;
mod tree;
mod work;
mod written;

use taffy::{AvailableSpace, NodeId, Size, compute_root_layout};
use vapors_text::FontSystem;

pub(crate) use boxes::{Content, LayoutBox};
pub(crate) use calcs::{Calcs, layout_calc};
pub(crate) use inline::{Collector, InlineRun, InlineSpan, ShapeHash};
mod row_bound;
pub(crate) mod row_defer;
pub(crate) mod row_record;
#[cfg(test)]
mod row_shadow;
pub(crate) use keep::KeptBoxes;
pub(crate) use lane_block_answer::narrow;
pub(crate) use lane_layout::LaneCounts;
pub(crate) use lane_set::{Lanes, SharedLanes};
pub(crate) use rebuilt::Rebuilt;
pub(crate) use reshaped::{Reshaped, Shared};
#[cfg(test)]
pub(crate) use row_shadow::RowActual;
pub(crate) use slots::{Key, Placed, Slots};
pub(crate) use text_cache::TextCache;
use tree::BoxTree;
pub(crate) use work::{LayoutWork, Settling};
pub(crate) use written::Written;

/// A box's border box in document coordinates, CSS pixels.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BoxRect {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

/// Lays the `placed` boxes out in a viewport of `size` CSS pixels, which is the
/// initial containing block: the root's percentages resolve against it,
/// and an `auto` height is still its content's. A box lent its cache
/// (`KeptBoxes::rebuild`) is not laid out again. Returns
/// them and what Taffy did (`LayoutWork`); `placed` gives their
/// border boxes. An empty tree (html `display: none`) lays out nothing.
/// Each of `settling.changed`, a rebuilt owner whose subtree changed,
/// is first settled (`isolated.rs`): laid out in isolation when that
/// answers as the box it replaced did, else its ancestors are laid out
/// again. A block container is laid out by its lane where it qualifies
/// (`lane_layout.rs`), its children `settling.built` this update laid
/// out again.
///
/// # Errors
/// A `calc()` that did not resolve (see `Calcs`), with what Taffy did
/// (boxed: the pair is wider than clippy's `Err` limit).
pub(crate) fn lay_out(
    placed: Placed,
    texts: (&mut FontSystem, &mut TextCache),
    scale: f32,
    size: (f32, f32),
    calcs: &Calcs,
    settling: Settling,
    regions: Option<&mut dyn region_eval::RegionEval>,
) -> Result<(Placed, LayoutWork), Box<(String, LayoutWork)>> {
    let (fonts, cache) = texts;
    let shared = std::rc::Rc::clone(&placed.lanes);
    let mut lanes = shared.borrow_mut();
    let lane_removed = std::mem::take(&mut lanes.removed);
    let mut tree = BoxTree {
        boxes: placed.boxes,
        fonts,
        cache,
        scale,
        calcs,
        written: Written::with_lane_removed(lane_removed),
        calls: 0,
        disowned: 0,
        lanes: &mut lanes,
        lanes_enabled: settling.lanes,
        stale: settling.built.into_iter().collect(),
        lane_counts: LaneCounts::default(),
        asides: lane_aside::Asides::default(),
        under_many: 0,
        alike: alike::Alike::default(),
        shells: block_shell::Shells::default(),
        // the evaluator's object lifetime shortened to this layout's
        regions: regions.map(|eval| eval as &mut dyn region_eval::RegionEval),
        row_programs: false,
    };
    let available = Size {
        width: AvailableSpace::Definite(size.0),
        height: AvailableSpace::Definite(size.1),
    };
    let settled = tree.settle(settling.changed);
    // With html `display: none` there is no box, so no root to lay out.
    if !tree.boxes.is_empty() {
        compute_root_layout(&mut tree, NodeId::from(0usize), available);
    }
    let work = work_of(&mut tree, settled);
    let boxes = tree.boxes;
    drop(lanes);
    match calcs.failure() {
        Some(failure) => Err(Box::new((failure, work))),
        None => Ok((
            Placed {
                boxes,
                slots: placed.slots,
                lanes: placed.lanes,
                scanned: placed.scanned,
            },
            work,
        )),
    }
}

/// What `tree`'s layout did, its changed owners `settled`.
fn work_of(tree: &mut BoxTree<'_>, settled: isolated::Settled) -> LayoutWork {
    LayoutWork {
        laid_out: tree.written.laid_out.len() - tree.alike.copied,
        calls: tree.calls,
        disowned: tree.disowned,
        settled,
        lanes: tree.lane_counts,
        written: std::mem::take(&mut tree.written),
    }
}

/// Each out-of-flow box's containing block, by box index.
pub(crate) fn containing_blocks(boxes: &[LayoutBox]) -> Vec<Option<usize>> {
    let mut containing = vec![None; boxes.len()];
    for (index, layout_box) in boxes.iter().enumerate() {
        for &hoisted in &layout_box.hoisted {
            containing[hoisted] = Some(index);
        }
    }
    containing
}

/// Each box's border box in document coordinates: its place in its
/// containing block's content, whose origin is that box's corner less
/// its scroll offset (`offsets`, by box index, in CSS pixels); and each
/// box's padding, read in the same pass. A lane child is where Taffy
/// puts it, its start from `lanes` added back, unless `framed` gives
/// its place along the axis in a lane frame of its own: then it is
/// there, and what is placed in it composes from it, as placement's
/// walk composes (`placement_walk.rs`, `put`), so a box far down its
/// scroll frame keeps its fractions of a pixel.
pub(crate) fn placed(
    (boxes, lanes): (&[LayoutBox], &Lanes),
    offsets: &[[f32; 2]],
    framed: &dyn Fn(usize) -> Option<f32>,
) -> (Vec<BoxRect>, Vec<taffy::Rect<f32>>) {
    let corner = |index: usize, origin: (f32, f32)| {
        let location = lanes.taffy_location(index, &boxes[index].layout);
        let y = framed(index).unwrap_or(origin.1 + location.y);
        (origin.0 + location.x, y)
    };
    let origins = crate::chain::by_containing_block(boxes, (0.0, 0.0), &|index, origin| {
        let (x, y) = corner(index, origin);
        (x - offsets[index][0], y - offsets[index][1])
    });
    (0..boxes.len())
        .map(|index| {
            let (x, y) = corner(index, origins[index]);
            let layout = &boxes[index].layout;
            let (width, height) = (layout.size.width, layout.size.height);
            (
                BoxRect {
                    x,
                    y,
                    width,
                    height,
                },
                layout.padding,
            )
        })
        .unzip()
}

#[cfg(test)]
#[path = "lay_out_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "fixed_text_tests.rs"]
mod fixed_text_tests;

#[cfg(test)]
#[path = "width_free_page.rs"]
mod width_free_page;

#[cfg(test)]
#[path = "width_free_boundary_tests.rs"]
mod width_free_boundary_tests;
#[cfg(test)]
#[path = "width_free_tests.rs"]
mod width_free_tests;

#[cfg(test)]
#[path = "width_free_answers_tests.rs"]
mod width_free_answers_tests;
#[cfg(test)]
#[path = "width_free_edge_tests.rs"]
mod width_free_edge_tests;
#[cfg(test)]
#[path = "width_free_isolated_tests.rs"]
mod width_free_isolated_tests;
#[cfg(test)]
#[path = "width_free_rebuild_tests.rs"]
mod width_free_rebuild_tests;
#[cfg(test)]
#[path = "width_free_refusal_tests.rs"]
mod width_free_refusal_tests;
#[cfg(test)]
#[path = "width_free_subtree_tests.rs"]
mod width_free_subtree_tests;

#[cfg(test)]
#[path = "hover_hint_tests.rs"]
mod hover_hint_tests;
