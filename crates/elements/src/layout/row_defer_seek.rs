//! Which rows must show after a pass: the deferred rows whose box,
//! widened by their own ink reach, meets the viewport. They are sought
//! among the rows whose box widened by the furthest reach of any
//! deferred row meets it; a built row stays built while it is one of
//! those. Each list's rows are read from its kept order
//! (`row_defer_order.rs`).

use rustc_hash::FxHashSet;
use vapors_dom::NodeId;

use super::Rows;
use crate::arena::Arena;
use crate::painted::Painted;

impl Rows {
    /// After a pass painted `painted` in a viewport `height` tall: the
    /// deferred rows that must show, now noted as built and to be
    /// marked. A built row that no longer meets the viewport is noted
    /// as leaving; a later update marks it.
    pub(super) fn settle(&mut self, arena: &Arena, painted: &Painted, height: f32) -> Vec<NodeId> {
        #[cfg(test)]
        {
            self.sought += 1;
        }
        // every row marked this update has been asked about by now
        self.left.clear();
        self.read_orders(arena);
        let mut on_screen = FxHashSet::default();
        for &list in &self.lists {
            on_screen.extend(self.meeting(painted, list, 0.0, height));
        }
        let deferred = |row: &&NodeId| self.deferred.contains_key(*row);
        let show: Vec<NodeId> = on_screen.iter().filter(deferred).copied().collect();
        let gone = |row: &&NodeId| !on_screen.contains(*row);
        self.leaving = self.built.iter().filter(gone).copied().collect();
        for row in &show {
            self.built_now(*row);
            self.built.insert(*row);
        }
        show
    }

    /// `list`'s rows, as last ordered, that must have their boxes when
    /// each is `moved` down the page from where `painted` has it: the
    /// built ones near the viewport, and the deferred ones whose own
    /// ink reaches it.
    pub(super) fn meeting<'r>(
        &'r self,
        painted: &'r Painted,
        list: NodeId,
        moved: f32,
        height: f32,
    ) -> impl Iterator<Item = NodeId> + 'r {
        let view = View {
            painted,
            moved,
            height,
        };
        let near = view.near(self.order.of(list), self.reach);
        let shows = move |row: &NodeId| match self.deferred.get(row) {
            Some(deferred) => view.meets(*row, deferred.reach),
            None => true,
        };
        near.filter(shows)
    }
}

/// The viewport, and where the last paint's boxes are in it now.
#[derive(Clone, Copy)]
struct View<'p> {
    painted: &'p Painted,
    /// How far down the page each box is from where the paint has it.
    moved: f32,
    /// The viewport's height.
    height: f32,
}

impl View<'_> {
    /// `row`'s top and bottom on the page.
    fn span(&self, row: NodeId) -> Option<(f32, f32)> {
        let rect = self.painted.own_border_box(row)?;
        Some((rect.y + self.moved, rect.y + rect.height + self.moved))
    }

    /// Whether `row`'s box widened by `reach` meets the viewport.
    fn meets(&self, row: NodeId, reach: f32) -> bool {
        let meets = |(top, bottom): (f32, f32)| top - reach < self.height && bottom + reach > 0.0;
        self.span(row).is_some_and(meets)
    }

    /// The rows of one list, in order, whose box widened by `reach`
    /// meets the viewport. The rows are in flow in a block container
    /// with margins that are not negative, so their boxes do not go up
    /// the page in order, and the two ends are found by halving.
    fn near(self, rows: &[NodeId], reach: f32) -> impl Iterator<Item = NodeId> + '_ {
        // a row with no box sorts with the rows above the viewport
        let above = |row: &NodeId| {
            self.span(*row)
                .is_none_or(|(_, bottom)| bottom + reach <= 0.0)
        };
        let not_below = |row: &NodeId| {
            self.span(*row)
                .is_none_or(|(top, _)| top - reach < self.height)
        };
        let first = rows.partition_point(above);
        let last = rows.partition_point(not_below).max(first);
        rows[first..last].iter().copied()
    }
}
