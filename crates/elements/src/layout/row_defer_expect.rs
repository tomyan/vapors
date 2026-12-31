//! The rows expected on screen, found before the boxes are built, so
//! that an update whose lists scroll or change is one pass. Each list's
//! rows are stacked from where the last paint put the list, moved by
//! what its scroll containers have scrolled since: each child's outer
//! height is its style's, in pixels. Where a height is not known so, or
//! a margin could collapse, the list's rows from there on are not
//! expected. A wrong or missing expectation costs a second pass and
//! nothing else: the rows that must show are always sought again from
//! the boxes painted (`row_defer_seek.rs`).

use rustc_hash::FxHashMap;
use taffy::{Display, Position};
use vapors_dom::NodeId;

use super::Rows;
use crate::arena::Arena;
use crate::document::Document;
use crate::layout::row_bound::{fixed_height, top_edge};
use crate::node::Kind;
use crate::painted::Painted;
use crate::style::UsedMap;
use crate::update::Viewport;

/// Where a list was at the last settle.
pub(super) struct Anchor {
    /// Its border box's top on the page.
    top: f32,
    /// Each scroll container above it with its vertical offset then.
    scrolled: Vec<(NodeId, f32)>,
    /// The viewport's height then.
    height: f32,
}

/// The lists' anchors, by list.
pub(super) type Anchors = FxHashMap<NodeId, Anchor>;

impl Document {
    /// After a settle: where each list of deferred rows is.
    pub(super) fn anchor_lists(&mut self, viewport: Viewport) {
        let Some(painted) = self.painted.as_ref() else {
            return;
        };
        let mut rows = self.row_defer.rows.borrow_mut();
        let lists: Vec<NodeId> = rows.lists.iter().copied().collect();
        rows.anchors.clear();
        for list in lists {
            let Some(rect) = painted.own_border_box(list) else {
                continue;
            };
            let anchor = Anchor {
                top: rect.y,
                scrolled: self.scrolled_above(list),
                height: viewport.height,
            };
            rows.anchors.insert(list, anchor);
        }
    }

    /// Each scroll container above `node`, with its vertical offset.
    fn scrolled_above(&self, node: NodeId) -> Vec<(NodeId, f32)> {
        let above = std::iter::successors(self.parent(node), |above| self.parent(*above));
        above
            .filter_map(|above| Some((above, self.scroll.get(above)?[1])))
            .collect()
    }

    /// Before the first pass builds its boxes, the styles settled:
    /// marks the deferred rows expected on screen to be built, and the
    /// built rows expected to have left to be asked again, in each list
    /// that scrolled or changed since the last settle.
    pub(crate) fn expect_rows(&mut self, viewport: Viewport, last: Option<&Painted>) {
        let (Some(kept), Some(last)) = (self.kept.as_ref(), last) else {
            return;
        };
        let mut rows = self.row_defer.rows.borrow_mut();
        if !rows.expecting() {
            return;
        }
        let (mut expected, mut gone) = (Vec::new(), Vec::new());
        for (&list, anchor) in &rows.anchors {
            // a list removed since: nothing is read of it
            if !self.arena.contains(list) {
                continue;
            }
            let Some(moved) = self.moved(list, anchor, viewport) else {
                continue;
            };
            let from = expected.len();
            let scene = Scene {
                used: &kept.used,
                last,
                height: viewport.height,
            };
            if self.expect_in(&rows, &scene, list, anchor.top, moved, &mut expected) {
                gone.extend(rows.built_under(&self.arena, list, &expected[from..]));
            }
        }
        for row in expected {
            if rows.expect(row) {
                self.boxes.marks.mark(row);
            }
        }
        for row in gone {
            rows.leave(row);
            self.boxes.marks.mark(row);
        }
    }

    /// How far down the page `list` is from where its anchor has it;
    /// `None` when it neither moved nor changed.
    fn moved(&self, list: NodeId, anchor: &Anchor, viewport: Viewport) -> Option<f32> {
        let scrolled = self.scrolled_above(list);
        let same =
            scrolled == anchor.scrolled && viewport.height.to_bits() == anchor.height.to_bits();
        if same && !self.boxes.marks.touches(list) {
            return None;
        }
        let moved = anchor.scrolled.iter().zip(&scrolled);
        Some(moved.map(|(was, is)| was.1 - is.1).sum())
    }

    /// Adds `list`'s rows expected on screen; whether every row that
    /// could be was placed, so the built rows not among them have left.
    fn expect_in(
        &self,
        rows: &Rows,
        scene: &Scene<'_>,
        list: NodeId,
        top: f32,
        moved: f32,
        expected: &mut Vec<NodeId>,
    ) -> bool {
        // where the last paint has the list's clips: an expectation
        let window = rows.window(scene.last, list, scene.height);
        if rows.order.current(list) && !self.boxes.marks.touches(list) {
            // only scrolled: each row is where the last paint has it, moved
            expected.extend(rows.meeting(scene.last, list, moved, window));
            return true;
        }
        let stack = Stack {
            arena: &self.arena,
            used: scene.used,
            reach: rows.reach,
            window,
        };
        stack.meeting(list, top + moved, expected)
    }
}

/// What an expectation reads besides the tree.
struct Scene<'a> {
    used: &'a UsedMap,
    /// The last paint.
    last: &'a Painted,
    /// The viewport's height.
    height: f32,
}

/// A list's children stacked down the page.
struct Stack<'a> {
    arena: &'a Arena,
    used: &'a UsedMap,
    /// How far a row's ink reaches past its box.
    reach: f32,
    /// Where rows must have their boxes.
    window: super::window::Window,
}

impl Stack<'_> {
    /// Adds to `expected` the children of `list`, its border box's top
    /// at `top`, that meet the viewport, up to the first child whose
    /// place is not known from its style; whether every child that
    /// could meet the viewport was placed.
    fn meeting(&self, list: NodeId, top: f32, expected: &mut Vec<NodeId>) -> bool {
        let Some(mut at) = self.used.get(&list).and_then(|used| top_edge(&used.layout)) else {
            return false;
        };
        at += top;
        for child in self.arena.each_child(list) {
            let Some(outer) = self.outer(child) else {
                return false;
            };
            if outer > 0.0 && self.window.meets(at - self.reach, at + outer + self.reach) {
                expected.push(child);
            }
            at += outer;
            if at - self.reach >= self.window.bottom {
                break;
            }
        }
        true
    }

    /// How far `child` moves the children after it down: 0 for one out
    /// of flow or with no box, `None` when its style does not say.
    fn outer(&self, child: NodeId) -> Option<f32> {
        match &self.arena.get(child, "row_defer").kind {
            Kind::Text(text) => text.trim().is_empty().then_some(0.0),
            Kind::Element(_) => {
                let style = &self.used.get(&child)?.layout;
                let out_of_flow =
                    style.display == Display::None || style.position == Position::Absolute;
                if out_of_flow {
                    return Some(0.0);
                }
                fixed_height(style)
            }
        }
    }
}
