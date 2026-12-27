//! What a region's root paints for its members (E559 P2 slice 5): the
//! text runs the nested layout built, each with its parent and place, and
//! the members and runs in tree order, which is the order today's paint
//! visits their boxes. Kept with the record, since the nested boxes are
//! dropped after layout.

use crate::layout::InlineRun;

/// One of a region's text runs: under the member `parent` (`None`: the
/// root), at `location` in its parent's border box, `size` wide and high.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RunRecord {
    pub(crate) parent: Option<usize>,
    pub(crate) location: [f32; 2],
    pub(crate) size: [f32; 2],
    pub(crate) run: InlineRun,
}

/// A member's box or a run, by index into the record's members or `runs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Entry {
    Member(usize),
    Run(usize),
}

/// A region's runs and its boxes' paint order.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct RegionContent {
    pub(crate) order: Vec<Entry>,
    pub(crate) runs: Vec<RunRecord>,
    /// A node-free instance's members' template styles, by member (E712
    /// proof mode); empty for every other region.
    pub(crate) template_styles: Vec<std::rc::Rc<crate::style::Used>>,
}
