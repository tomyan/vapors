//! What the nested region evaluator did, counted: the scratch cost a
//! region costs (`region_nested.rs`).

/// What the evaluator did: the scratch cost a region costs (E601 condition 2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct NestedCounts {
    /// Region layouts asked of it (cache misses of a root).
    pub(crate) evaluations: usize,
    /// Boxes built into the scratch list, summed over evaluations.
    pub(crate) boxes_visited: usize,
    /// Times the scratch list's storage grew.
    pub(crate) allocations: usize,
    /// Member walks: roots compared in full, their fingerprints alike.
    pub(crate) member_walks: usize,
    /// Records copied from an alike root's, members mapped by position,
    /// in place of an evaluation (E606-RU, `region_reuse.rs`).
    pub(crate) copies: usize,
    /// Kept records `keep_regions` checked for a root no longer standing
    /// as a region (`region_held.rs` `regions_gone`).
    pub(crate) standing_checks: usize,
    /// Times the kept regions were copied, being shared with the last
    /// paint when this layout changed them (`region_held.rs`).
    pub(crate) snapshot_clones: usize,
    /// Members built by the evaluator: an ask with no build held.
    pub(crate) member_builds: usize,
    /// Asks served by the guard's member build (`region_nested_keep.rs`).
    pub(crate) guard_builds_used: usize,
    /// Most roots holding boxes at once, guard builds or kept trees.
    pub(crate) held_roots_peak: usize,
    /// Most bytes those boxes' storage held at once.
    pub(crate) held_bytes_peak: usize,
    /// Region roots compared with an earlier root found by the lookup
    /// (`region_nested_reuse.rs`), reuse on.
    pub(crate) comparisons: usize,
    /// Subtrees looked up for alike answers within nested trees.
    pub(crate) nested_lookups: usize,
    /// Lanes laid out in nested trees, summed over evaluations.
    pub(crate) nested_lanes: usize,
    /// Guard builds dropped when their root's copy was noted.
    pub(crate) dropped_at_copy: usize,
    /// Builds and trees dropped at the end of the layout, never asked
    /// for a final layout (a root that took a copy, for one).
    pub(crate) kept_dropped_unasked: usize,
    /// Asks the row program answered with no nested tree (`region_row.rs`).
    pub(crate) programs: usize,
    /// Of those, the asks answered from a root's kept shape, no member
    /// box built (`region_nested_row.rs`).
    pub(crate) unbuilt: usize,
    /// Asks it left to the nested tree: the root is not a row in its form.
    pub(crate) left_form: usize,
    /// Asks it left to the nested tree: a row in its form, asked a way
    /// it does not answer.
    pub(crate) left_ask: usize,
    /// Roots admitted as repeats of an earlier root of the same build,
    /// with no guard build (`region_repeat.rs`).
    pub(crate) repeats: usize,
    /// Boxes of members and their texts the build guard built, taken
    /// by this layout: built outside the main tree, so not in
    /// `UpdateCounts::boxes_built` (`region_nested_keep.rs`).
    pub(crate) guard_member_boxes: usize,
    /// Members and runs the row program wrote into records: placed
    /// there, not by the placement walk, so not in
    /// `UpdateCounts::boxes_placed` (`region_nested_row.rs`).
    pub(crate) row_members_recorded: usize,
    /// Items the row program sized when it read a root's shape: a text
    /// measured or a fixed size read, once a shape. The members' layout
    /// work under the program: its answers after that are arithmetic,
    /// and no member box is asked for a layout, so none is in
    /// `UpdateCounts::layout_calls` (`region_nested_row.rs`).
    pub(crate) row_items_sized: usize,
    /// The members and runs of the records dropped because their root's
    /// box is no longer a region root's (`region_held.rs` `keep_regions`).
    pub(crate) members_forgotten: usize,
}
